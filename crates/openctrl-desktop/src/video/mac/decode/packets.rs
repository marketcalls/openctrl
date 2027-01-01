//! What is in a video without decoding it, in the form in which an encoder of Windows gives it. So a Mac can try what is written
//! there.

use super::*;
use objc2_core_media::{CMFormatDescription, CMVideoFormatDescriptionGetH264ParameterSetAtIndex};
use std::ptr;

pub struct Packets {
    pub pictures: Vec<(Duration, Vec<u8>)>,
    /// Of each track.
    pub sounds: Vec<Vec<Vec<u8>>>,
}

const MARK: [u8; 4] = [0, 0, 0, 1];

impl Source {
    pub fn packets(&self) -> Packets {
        let all = |track: &AVAssetTrack| {
            // SAFETY: without settings the system gives what is in the file.
            let output = unsafe {
                AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                    track, None,
                )
            };
            let run = Run::start(&self.asset, output, Duration::ZERO).unwrap();
            let pieces = std::iter::from_fn(move || {
                run.next(|piece, time| {
                    // SAFETY: only reads.
                    let sets = unsafe { piece.format_description() };
                    Some((time, bytes(piece)?, sizes(piece), sets))
                })
            });
            pieces.map(Result::unwrap).collect::<Vec<_>>()
        };
        let pictures = all(&self.picture).into_iter().enumerate();
        let pictures = pictures.map(|(index, (time, data, _, format))| {
            let mut unit = match index {
                0 => sets(&format.unwrap()),
                _ => Vec::new(),
            };
            unit.extend(marked(&data));
            (time, unit)
        });
        let packets = |track: &Retained<AVAssetTrack>| {
            let mut packets = Vec::new();
            for (_, data, sizes, _) in all(track) {
                let mut rest = data.as_slice();
                for size in sizes {
                    let (packet, later) = rest.split_at(size);
                    packets.push(packet.to_vec());
                    rest = later;
                }
            }
            packets
        };
        Packets {
            pictures: pictures.collect(),
            sounds: self.sounds.iter().map(packets).collect(),
        }
    }
}

fn bytes(piece: &CMSampleBuffer) -> Option<Vec<u8>> {
    // SAFETY: the system writes no more bytes than there is room for.
    unsafe {
        let data = piece.data_buffer()?;
        let mut bytes = vec![0_u8; data.data_length()];
        let first = NonNull::from(bytes.as_mut_slice()).cast();
        (data.copy_data_bytes(0, bytes.len(), first) == 0).then_some(bytes)
    }
}

fn sizes(piece: &CMSampleBuffer) -> Vec<usize> {
    // SAFETY: only reads, and only packets that are there.
    unsafe {
        let all = 0..piece.num_samples();
        all.map(|index| piece.sample_size(index)).collect()
    }
}

/// Marks instead of the lengths that stand in the file.
fn marked(mut data: &[u8]) -> Vec<u8> {
    let mut all = Vec::new();
    while let Some((length, rest)) = data.split_first_chunk::<4>() {
        let (unit, rest) = rest.split_at(u32::from_be_bytes(*length) as usize);
        all.extend(MARK);
        all.extend(unit);
        data = rest;
    }
    all
}

fn sets(format: &CMFormatDescription) -> Vec<u8> {
    let mut all = Vec::new();
    for index in 0..2 {
        let (mut first, mut length) = (ptr::null(), 0);
        // SAFETY: a video of H.264 has both, and they live as long as the description.
        unsafe {
            let status = CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                format,
                index,
                &raw mut first,
                &raw mut length,
                ptr::null_mut(),
                ptr::null_mut(),
            );
            assert_eq!(status, 0);
            all.extend(MARK);
            all.extend(std::slice::from_raw_parts(first, length));
        }
    }
    all
}
