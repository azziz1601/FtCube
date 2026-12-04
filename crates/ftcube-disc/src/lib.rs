use std::fmt;
use std::io::{self, Read};

/// The GameCube disc header occupies the first 0x400 bytes of a disc image.
pub const HEADER_LEN: usize = 0x400;
const TITLE_OFFSET: usize = 0x20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscHeader {
    game_code: [u8; 4],
    maker_code: [u8; 2],
    pub disc_number: u8,
    pub version: u8,
    pub title: String,
}

#[derive(Debug)]
pub enum DiscError {
    Io(io::Error),
    TooShort,
    InvalidHeader,
}

impl fmt::Display for DiscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error while reading disc header: {error}"),
            Self::TooShort => write!(f, "file is smaller than a GameCube disc header"),
            Self::InvalidHeader => write!(f, "header does not look like a GameCube disc"),
        }
    }
}

impl std::error::Error for DiscError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::TooShort | Self::InvalidHeader => None,
        }
    }
}

impl From<io::Error> for DiscError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl DiscHeader {
    pub fn parse(header: &[u8]) -> Result<Self, DiscError> {
        if header.len() < HEADER_LEN {
            return Err(DiscError::TooShort);
        }

        let id = &header[..6];
        if !id
            .iter()
            .all(|byte| byte.is_ascii_graphic() || *byte == b' ')
        {
            return Err(DiscError::InvalidHeader);
        }

        let mut game_code = [0u8; 4];
        game_code.copy_from_slice(&header[..4]);

        let mut maker_code = [0u8; 2];
        maker_code.copy_from_slice(&header[4..6]);

        let raw_title = &header[TITLE_OFFSET..HEADER_LEN];
        let title_end = raw_title
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(raw_title.len());
        let title = String::from_utf8_lossy(&raw_title[..title_end])
            .trim()
            .to_string();

        Ok(Self {
            game_code,
            maker_code,
            disc_number: header[6],
            version: header[7],
            title,
        })
    }

    pub fn read_from<R: Read>(mut reader: R) -> Result<Self, DiscError> {
        let mut header = [0u8; HEADER_LEN];
        reader.read_exact(&mut header)?;
        Self::parse(&header)
    }

    pub fn game_code_string(&self) -> String {
        String::from_utf8_lossy(&self.game_code).into_owned()
    }

    pub fn maker_code_string(&self) -> String {
        String::from_utf8_lossy(&self.maker_code).into_owned()
    }

    pub fn id_string(&self) -> String {
        format!("{}{}", self.game_code_string(), self.maker_code_string())
    }

    pub fn report(&self) -> String {
        format!(
            "Disc ID:       {}\nTitle:         {}\nMaker:         {}\nDisc number:   {}\nVersion:       {}",
            self.id_string(),
            self.title,
            self.maker_code_string(),
            self.disc_number,
            self.version
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_header() -> [u8; HEADER_LEN] {
        let mut header = [0u8; HEADER_LEN];
        header[..6].copy_from_slice(b"GFTE01");
        header[6] = 0;
        header[7] = 2;
        header[TITLE_OFFSET..TITLE_OFFSET + 11].copy_from_slice(b"FtCube Test");
        header
    }

    #[test]
    fn parses_a_gamecube_header() {
        let disc = DiscHeader::parse(&sample_header()).expect("header should parse");
        assert_eq!(disc.id_string(), "GFTE01");
        assert_eq!(disc.title, "FtCube Test");
        assert_eq!(disc.disc_number, 0);
        assert_eq!(disc.version, 2);
    }

    #[test]
    fn rejects_short_headers() {
        assert!(matches!(
            DiscHeader::parse(&[0u8; 12]),
            Err(DiscError::TooShort)
        ));
    }

    #[test]
    fn rejects_non_text_ids() {
        let mut header = sample_header();
        header[0] = 0;
        assert!(matches!(
            DiscHeader::parse(&header),
            Err(DiscError::InvalidHeader)
        ));
    }

    #[test]
    fn reads_from_a_stream() {
        let header = sample_header();
        let disc = DiscHeader::read_from(header.as_slice()).expect("stream should parse");
        assert_eq!(disc.title, "FtCube Test");
    }
}
