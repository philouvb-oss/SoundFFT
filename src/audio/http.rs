use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Mutex;

use anyhow::{Result, anyhow};
use symphonia::core::io::MediaSource;
use symphonia::core::probe::Hint;

/// Flux HTTP(S) non seekable, wrapper compatible avec Symphonia.
struct HttpMedia<R> {
    response: Mutex<R>,
    position: u64,
    length: Option<u64>,
}

impl<R: Read + Send> Read for HttpMedia<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut response = self
            .response
            .lock()
            .map_err(|_| io::Error::other("verrou du flux HTTP corrompu"))?;
        let read = response.read(buf)?;
        self.position += read as u64;
        Ok(read)
    }
}

impl<R> Seek for HttpMedia<R> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        match position {
            SeekFrom::Current(0) => Ok(self.position),
            SeekFrom::Start(0) if self.position == 0 => Ok(0),
            _ => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "flux HTTP non seekable",
            )),
        }
    }
}

impl<R: Read + Send> MediaSource for HttpMedia<R> {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        self.length
    }
}

/// Ouvre une URL audio et fournit l'indice de format Symphonia.
pub fn open(url: &str) -> Result<(Box<dyn MediaSource>, Hint)> {
    let parsed = reqwest::Url::parse(url).map_err(|error| anyhow!("URL invalide : {error}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(anyhow!("seuls HTTP et HTTPS sont pris en charge"));
    }

    let response = reqwest::blocking::Client::new()
        .get(parsed.clone())
        .send()?
        .error_for_status()?;
    let length = response.content_length();

    let mut hint = Hint::new();
    if let Some(extension) = parsed
        .path()
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, extension)| extension)
    {
        hint.with_extension(extension);
    }

    let media = HttpMedia {
        response: Mutex::new(response),
        position: 0,
        length,
    };
    Ok((Box::new(media), hint))
}

#[cfg(test)]
mod tests {
    use super::HttpMedia;
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::Mutex;
    use symphonia::core::io::MediaSource;

    #[test]
    fn reads_and_rejects_seeking() {
        let mut media = HttpMedia {
            response: Mutex::new(std::io::Cursor::new(vec![1_u8, 2, 3])),
            position: 0,
            length: Some(3),
        };
        assert!(!media.is_seekable());
        assert_eq!(media.byte_len(), Some(3));

        let mut bytes = [0_u8; 2];
        assert_eq!(media.read(&mut bytes).unwrap(), 2);
        assert_eq!(bytes, [1, 2]);
        assert_eq!(media.stream_position().unwrap(), 2);
        assert!(media.seek(SeekFrom::Start(0)).is_err());
    }
}
