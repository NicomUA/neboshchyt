use super::*;

#[test]
fn disabled_audio_does_not_spawn_a_worker() {
  let mut audio = Audio::default();
  audio.play(Cue::Win);
  audio.set_ambient(true);
  audio.set_enabled(true);
  assert!(audio.worker.is_none());
  assert!(!audio.ambient);
}

#[test]
fn a_failed_audio_open_disables_playback_without_starting_another_worker() {
  let device = Arc::new(DeviceStatus {
    state: Mutex::new((Availability::Checking, None)),
    opening: Mutex::new(()),
  });
  assert_eq!(device.try_open(|| Some(())), Some(()));
  assert_eq!(device.get(), Availability::Available);
  assert_eq!(device.try_open(|| None::<()>), None);
  assert_eq!(device.get(), Availability::Unavailable);

  let mut audio = Audio {
    device,
    ..Audio::default()
  };
  audio.set_enabled(true);
  audio.set_ambient(true);
  audio.play(Cue::Win);
  assert!(!audio.enabled);
  assert!(!audio.ambient);
  assert!(audio.worker.is_none());
}

#[test]
fn every_bundled_track_decodes_to_audible_samples() {
  for cue in [
    Cue::Click,
    Cue::Scan,
    Cue::Low,
    Cue::High,
    Cue::Hit,
    Cue::Win,
    Cue::Fail,
    Cue::Achievement,
  ] {
    let track = Track::new(cue.wav()).unwrap();
    assert!(
      track.samples.iter().any(|sample| *sample != 0),
      "{cue:?} is silent"
    );
    assert_eq!(track.rate, 22_050);
    assert!(Track::new(&cue.wav()[..20]).is_none());
  }
  for track in AmbientTrack::ALL {
    let wav = track.wav();
    let decoded = Track::new(wav).unwrap();
    assert!(
      decoded.samples.iter().any(|sample| *sample != 0),
      "{track:?} is silent"
    );
    assert_eq!(decoded.rate, 11_025);
    assert!(Track::new(&wav[..20]).is_none());
    assert_eq!(AmbientTrack::from_u8(track as u8), track);
  }
}

#[test]
fn each_volume_can_mute_its_track_independently() {
  for (volumes, expected) in [([0, 70], 7000), ([50, 0], 5000), ([0, 0], 0)] {
    let track = || {
      Some(Track {
        samples: vec![0x2710],
        rate: 22_050,
        phase: 0,
      })
    };
    let mut samples = [0];
    mix(&mut samples, 22_050, &mut track(), &mut track(), volumes);
    assert_eq!(samples, [expected]);
  }
}

#[test]
fn mixer_resamples_the_cue_and_loops_the_ambient_without_overflow() {
  let mut ambient = Some(Track {
    samples: vec![i16::MAX, 0],
    rate: 22_050,
    phase: 0,
  });
  let mut effect = Some(Track {
    samples: vec![i16::MAX],
    rate: 22_050,
    phase: 0,
  });
  let mut samples = [0; 5];
  mix(&mut samples, 44_100, &mut ambient, &mut effect, [50, 70]);
  assert_eq!(samples, [i16::MAX, i16::MAX, 0, 0, i16::MAX / 2]);
  assert!(effect.is_none());
}
