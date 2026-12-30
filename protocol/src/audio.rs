//! Dedicated child stdout carries only 10 ms packets, f32 stereo at 48 kHz.
//! Both endpoints are built together. Reject unexpected bytes rather than
//! interpreting console output or an incompatible renderer as audio.
use std::io::{self, Read, Write};
pub const RATE: usize = 48_000;
pub const FRAMES: usize = RATE / 100;
pub type Packet = [[f32; 2]; FRAMES];
const MAGIC: &[u8; 4] = b"RPA1";
const SIZE: usize = 4 + 8 * FRAMES;

pub fn write(out: &mut impl Write, packet: &Packet) -> io::Result<()> {
    let mut buf = [0; SIZE];
    buf[..4].copy_from_slice(MAGIC);
    for (sample, dst) in packet
        .as_flattened()
        .iter()
        .zip(buf[4..].chunks_exact_mut(4))
    {
        let v = if sample.is_finite() {
            sample.clamp(-1., 1.)
        } else {
            0.
        };
        dst.copy_from_slice(&v.to_le_bytes());
    }
    out.write_all(&buf)?;
    out.flush()
}

pub fn read(input: &mut impl Read, packet: &mut Packet) -> io::Result<()> {
    let mut buf = [0; SIZE];
    input.read_exact(&mut buf)?;
    if &buf[..4] != MAGIC {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for (src, dest) in buf[4..].chunks_exact(4).zip(packet.as_flattened_mut()) {
        let v = f32::from_le_bytes(src.try_into().unwrap());
        if !(-1.0..=1.0).contains(&v) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        *dest = v;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_roundtrip_and_validation() {
        let mut block = [[0.75, -0.25]; FRAMES];
        block[0] = [f32::NAN, 1.3];
        let mut buf = vec![];
        write(&mut buf, &block).unwrap();
        let mut output = [[0.; 2]; FRAMES];
        read(&mut &buf[..], &mut output).unwrap();
        assert_eq!(output[0], [0., 1.]);
        assert_eq!(output[1..], block[1..]);
        assert!(read(&mut &buf[..SIZE - 1], &mut output).is_err());
        buf[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(read(&mut &buf[..], &mut output).is_err());
        buf[0] = 0;
        assert!(read(&mut &buf[..], &mut output).is_err());
    }
}
