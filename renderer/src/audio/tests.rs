//! Test the media backend without Winit, a GPU, or an audio device.
use super::*;
use servo_media::audio::{
    AudioBackend,
    block::{Block, Chunk},
    sink::AudioSink,
};

#[test]
fn stereo_player_and_webaudio_without_gl() {
    // A ten millisecond, 48 kHz stereo WAV with a left-channel impulse.
    let mut wav = b"RIFF\xA4\x07\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x80\xBB\0\0\0\xEE\x02\0\x04\0\x10\0data\x80\x07\0\0".to_vec();
    assert_eq!(wav.len(), 44);
    wav.resize(44 + FRAMES * 4, 0);
    wav[44..46].copy_from_slice(&16384i16.to_le_bytes());

    let (tx, tracks) = mpsc::channel();
    assert!(INPUTS.set(tx).is_ok());
    let (send, events) = mpsc::channel();
    let callback = GenericCallback::new(move |event| send.send(event.unwrap()).unwrap()).unwrap();
    let player = player::Alert::new(callback, None, None);
    let html = tracks.recv().unwrap().upgrade().unwrap();
    player.push_data(wav).unwrap();
    player.end_of_stream().unwrap();
    let wait = Duration::from_secs(5);
    assert!(matches!(
        events.recv_timeout(wait).unwrap(),
        PlayerEvent::MetadataUpdated(_)
    ));
    player.play().unwrap();

    // Add a right-channel Web Audio impulse using the real sink.
    let sink = ObsBackend::make_sink().unwrap();
    let (wake, _rx) = mpsc::channel();
    sink.init(audio::RATE as f32, wake).unwrap();
    let web = tracks.recv().unwrap().upgrade().unwrap();
    let mut block = Block::for_channels_explicit(2);
    block.data_chan_mut(1)[1] = -0.25;
    sink.push_data(Chunk::new(block)).unwrap();
    sink.play().unwrap();
    let mut packet = [[0.; 2]; FRAMES];
    html.mix(&mut packet);
    web.mix(&mut packet);
    let mut bytes = Vec::new();
    audio::write(&mut bytes, &packet).unwrap();
    let mut decoded = [[0.; 2]; FRAMES];
    audio::read(&mut bytes.as_slice(), &mut decoded).unwrap();
    assert_eq!(decoded[0], [0.5, 0.]);
    assert_eq!(decoded[1], [0., -0.25]);
    assert!(decoded[2..].iter().all(|v| *v == [0.; 2]));

    player.pause().unwrap();
    player.seek(0.).unwrap();
    player.play().unwrap();
    let mut repeat = [[0.; 2]; FRAMES];
    html.mix(&mut repeat);
    assert_eq!(repeat[0], [0.5, 0.]);
}
