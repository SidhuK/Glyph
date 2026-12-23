use std::io::Write as _;

use flate2::{write::DeflateEncoder, Compression, Crc};

const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_CENTRAL: u32 = 0x0605_4b50;
const VERSION: u16 = 20;
const UTF8_NAMES: u16 = 1 << 11;
const DEFLATED: u16 = 8;
const MIDNIGHT: u16 = 0;
const FIRST_DAY: u16 = (1 << 5) | 1;

#[derive(Default)]
pub(super) struct ZipWriter {
    bytes: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

fn put16(out: &mut Vec<u8>, values: &[u16]) {
    values
        .iter()
        .for_each(|value| out.extend(value.to_le_bytes()));
}

fn put32(out: &mut Vec<u8>, values: &[u32]) {
    values
        .iter()
        .for_each(|value| out.extend(value.to_le_bytes()));
}

fn size(length: usize) -> Result<u32, String> {
    u32::try_from(length).map_err(|_| "The document is too large.".to_owned())
}

impl ZipWriter {
    pub fn add(&mut self, name: &str, content: &[u8]) -> Result<(), String> {
        let offset = size(self.bytes.len())?;
        let mut crc = Crc::new();
        crc.update(content);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        let packed = encoder
            .write_all(content)
            .and_then(|()| encoder.finish())
            .map_err(|error| error.to_string())?;
        let sizes = [crc.sum(), size(packed.len())?, size(content.len())?];
        let name_length = u16::try_from(name.len()).map_err(|error| error.to_string())?;
        let shared = [VERSION, UTF8_NAMES, DEFLATED, MIDNIGHT, FIRST_DAY];

        put32(&mut self.bytes, &[LOCAL_HEADER]);
        put16(&mut self.bytes, &shared);
        put32(&mut self.bytes, &sizes);
        put16(&mut self.bytes, &[name_length, 0]);
        self.bytes.extend(name.as_bytes());
        self.bytes.extend(packed);

        put32(&mut self.central, &[CENTRAL_HEADER]);
        put16(&mut self.central, &[VERSION]);
        put16(&mut self.central, &shared);
        put32(&mut self.central, &sizes);
        put16(&mut self.central, &[name_length, 0, 0, 0, 0]);
        put32(&mut self.central, &[0, offset]);
        self.central.extend(name.as_bytes());
        self.count = self
            .count
            .checked_add(1)
            .ok_or("The document has too many pictures.")?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        let place = [size(self.central.len())?, size(self.bytes.len())?];
        self.bytes.append(&mut self.central);
        put32(&mut self.bytes, &[END_OF_CENTRAL]);
        put16(&mut self.bytes, &[0, 0, self.count, self.count]);
        put32(&mut self.bytes, &place);
        put16(&mut self.bytes, &[0]);
        Ok(self.bytes)
    }
}
