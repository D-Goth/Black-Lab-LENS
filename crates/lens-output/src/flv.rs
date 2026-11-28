use std::io::{self, Read};

const MAX_TAG_BYTES: usize = 16 * 1024 * 1024;

// [OUT-08]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlvTag {
    pub kind: u8,
    pub timestamp: u32,
    pub data: Vec<u8>,
}

impl FlvTag {
    pub const AUDIO: u8 = 8;
    pub const VIDEO: u8 = 9;
    pub const SCRIPT: u8 = 18;

    // [OUT-37]
    pub fn is_sequence_header(&self) -> bool {
        match self.kind {
            Self::VIDEO => self.data.len() > 1 && self.data[0] & 0x0f == 7 && self.data[1] == 0,
            Self::AUDIO => self.data.len() > 1 && self.data[0] >> 4 == 10 && self.data[1] == 0,
            _ => false,
        }
    }

    // [OUT-38]
    pub fn is_keyframe(&self) -> bool {
        self.kind == Self::VIDEO && !self.data.is_empty() && self.data[0] >> 4 == 1
    }
}

// [OUT-09]
pub struct FlvReader<R> {
    inner: R,
    header_read: bool,
}

impl<R: Read> FlvReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            header_read: false,
        }
    }

    fn read_header(&mut self) -> io::Result<()> {
        let mut header = [0u8; 9];
        self.inner.read_exact(&mut header)?;
        if &header[..3] != b"FLV" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "flux FLV invalide",
            ));
        }
        let offset = u32::from_be_bytes([header[5], header[6], header[7], header[8]]) as usize;
        if offset > 9 {
            let mut skip = vec![0u8; offset - 9];
            self.inner.read_exact(&mut skip)?;
        }
        self.header_read = true;
        Ok(())
    }

    // [OUT-10]
    pub fn next_tag(&mut self) -> io::Result<Option<FlvTag>> {
        if !self.header_read {
            self.read_header()?;
        }
        let mut previous_size = [0u8; 4];
        match self.inner.read_exact(&mut previous_size) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let mut head = [0u8; 11];
        match self.inner.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let size = u32::from_be_bytes([0, head[1], head[2], head[3]]) as usize;
        if size > MAX_TAG_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bloc FLV trop gros",
            ));
        }
        let timestamp = u32::from_be_bytes([head[7], head[4], head[5], head[6]]);
        let mut data = vec![0u8; size];
        self.inner.read_exact(&mut data)?;
        Ok(Some(FlvTag {
            kind: head[0] & 0x1f,
            timestamp,
            data,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(kind: u8, ts: u32, data: &[u8]) -> Vec<u8> {
        let mut out = vec![kind];
        out.extend_from_slice(&(data.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(&ts.to_be_bytes()[1..]);
        out.push((ts >> 24) as u8);
        out.extend_from_slice(&[0, 0, 0]);
        out.extend_from_slice(data);
        out
    }

    fn stream(tags: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"FLV\x01\x05\x00\x00\x00\x09".to_vec();
        let mut prev = 0u32;
        for t in tags {
            out.extend_from_slice(&prev.to_be_bytes());
            out.extend_from_slice(t);
            prev = t.len() as u32;
        }
        out
    }

    #[test]
    fn lecture_de_blocs_audio_video() {
        let bytes = stream(&[
            tag(9, 0, &[0x17, 0, 1]),
            tag(8, 23, &[0xaf, 1]),
            tag(9, 0x0100_0010, &[0x27]),
        ]);
        let mut r = FlvReader::new(bytes.as_slice());
        let a = r.next_tag().unwrap().unwrap();
        assert_eq!((a.kind, a.timestamp, a.data.len()), (FlvTag::VIDEO, 0, 3));
        let b = r.next_tag().unwrap().unwrap();
        assert_eq!((b.kind, b.timestamp), (FlvTag::AUDIO, 23));
        let c = r.next_tag().unwrap().unwrap();
        assert_eq!(c.timestamp, 0x0100_0010);
        assert!(r.next_tag().unwrap().is_none());
    }

    #[test]
    fn en_tetes_et_images_cles() {
        let avc_header = FlvTag {
            kind: FlvTag::VIDEO,
            timestamp: 0,
            data: vec![0x17, 0, 0, 0, 0],
        };
        let keyframe = FlvTag {
            kind: FlvTag::VIDEO,
            timestamp: 0,
            data: vec![0x17, 1, 0, 0, 0],
        };
        let inter = FlvTag {
            kind: FlvTag::VIDEO,
            timestamp: 33,
            data: vec![0x27, 1, 0, 0, 0],
        };
        let aac_header = FlvTag {
            kind: FlvTag::AUDIO,
            timestamp: 0,
            data: vec![0xaf, 0, 0x11],
        };
        let aac = FlvTag {
            kind: FlvTag::AUDIO,
            timestamp: 21,
            data: vec![0xaf, 1, 0x21],
        };
        assert!(avc_header.is_sequence_header() && aac_header.is_sequence_header());
        assert!(!keyframe.is_sequence_header() && !aac.is_sequence_header());
        assert!(keyframe.is_keyframe() && !inter.is_keyframe() && !aac.is_keyframe());
    }

    #[test]
    fn un_flux_qui_n_est_pas_du_flv_est_refuse() {
        let mut r = FlvReader::new(&b"MKV\x01\x05\x00\x00\x00\x09"[..]);
        assert!(r.next_tag().is_err());
    }

    #[test]
    fn un_bloc_geant_est_refuse() {
        let mut bytes = b"FLV\x01\x05\x00\x00\x00\x09\x00\x00\x00\x00".to_vec();
        bytes.extend_from_slice(&[9, 0x7f, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0]);
        let mut r = FlvReader::new(bytes.as_slice());
        assert!(r.next_tag().is_err());
    }
}
