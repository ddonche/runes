use super::*;
use runes_core::runes::{Dictionary, Layout, Movement, Pass, Sequence, Tokenization};
use std::fs;

#[test]
fn named_preset_retains_original_values_and_decrypts_with_defaults() -> Result<()> {
    use runes_core::runes::{Interpretation, NamedSource};
    let config = Configuration {
        sources: vec![NamedSource {
            name: "shared".into(),
            values: Sequence::Repeat(vec![17, 500, 2, 9000, 43, 1]),
        }],
        directions: Sequence::Named {
            name: "shared".into(),
            rule: Interpretation::Replace(vec![(17, 3), (500, 4), (9000, 5), (43, 6)]),
        },
        distances: Sequence::Named {
            name: "shared".into(),
            rule: Interpretation::Literal,
        },
        ..Configuration::default()
    };
    let preset = settings::decode_preset(&settings::encode_preset(&config)?)?;
    assert_eq!(preset, config);
    let text = "GOBLIN SAY HELLO\r\n";
    let key = [17; 32];
    let Output::Text(message) = transform(Input::Text(text.into()), &key, true, &preset)? else {
        panic!()
    };
    let Output::Text(plain) =
        transform(Input::Text(message), &key, false, &Configuration::default())?
    else {
        panic!()
    };
    assert_eq!(plain, text);
    Ok(())
}

#[test]
fn desktop_presets_preserve_one_based_lists_and_upgrade_legacy_indices() -> Result<()> {
    let mut config = custom();
    config.start = Sequence::Repeat(vec![4, 1, 2]);
    assert_eq!(
        settings::decode_preset(&settings::encode_preset(&config)?)?,
        config
    );
    let mut legacy = config.clone();
    legacy.start = Sequence::Repeat(vec![3, 0, 1]);
    legacy.movement = Movement::Switch(Sequence::Repeat(vec![0, 3, 1, 2]));
    assert_eq!(
        settings::decode_preset(&serde_json::to_vec(&legacy)?)?,
        config
    );
    let standard = Configuration::default();
    assert_eq!(
        settings::decode_preset(&settings::encode_preset(&standard)?)?,
        standard
    );
    Ok(())
}

#[test]
fn bundled_preset_and_named_cli_message_work_in_desktop() -> Result<()> {
    let config = settings::decode_preset(include_bytes!("../Shared steps.json"))?;
    assert_eq!(config.sources.len(), 1);
    assert_eq!(
        config.sources[0].values,
        Sequence::Repeat(vec![7, 3, 4, 1, 2])
    );
    assert_eq!(config.hops, config.distances);
    assert!(matches!(&config.hops, Sequence::Named { name, .. } if name == "steps"));
    let key = std::array::from_fn(|i| i as u8);
    let message = include_str!("../../runes-core/tests/integrated-v3-named.txt").trim_end();
    let Output::Text(text) = transform(
        Input::Text(message.into()),
        &key,
        false,
        &Configuration::default(),
    )?
    else {
        panic!()
    };
    assert_eq!(text, "GOBLIN SAY HELLO");
    let Output::Text(encoded) = transform(Input::Text(text.clone()), &key, true, &config)? else {
        panic!()
    };
    assert_eq!(runes::decrypt(&encoded, &key)?, text.as_bytes());
    Ok(())
}

#[test]
fn desktop_opens_messages_from_all_three_packaged_cli_versions() -> Result<()> {
    let key = std::array::from_fn(|i| i as u8);
    let v1 = include_str!("../../runes-core/tests/integrated-v1.txt");
    let v2 = include_str!("../../runes-core/tests/integrated-v2.txt");
    let v3 = include_str!("../../runes-core/tests/integrated-v3.txt");
    for (message, expected) in v1
        .lines()
        .chain(v2.lines())
        .map(|m| (m, "GOBLIN"))
        .chain(v3.lines().map(|m| (m, "GOBLIN SAY HELLO")))
    {
        let Output::Text(text) =
            transform(Input::Text(message.to_owned()), &key, false, &custom())?
        else {
            panic!("expected a text message")
        };
        assert_eq!(text, expected);
    }
    Ok(())
}

#[test]
fn opening_a_dropped_message_preserves_the_text_workspace() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("note.runes");
    let key = generate_key()?;
    let message = runes::encrypt(b"GOBLIN", &key, &Configuration::default())?;
    save(&path, message.as_bytes())?;
    let mut app = App::new(&egui::Context::default());
    app.input = "GOBLIN".into();
    app.output = Some(message.clone());
    app.choose_file(path.clone())?;
    assert!(app.page == Page::Files && !app.encrypt);
    assert_eq!(app.file.as_ref(), Some(&path));
    app.switch_page(Page::Text);
    assert!(app.encrypt);
    assert_eq!(app.input, "GOBLIN");
    assert_eq!(app.output, Some(message));
    app.switch_page(Page::Files);
    assert!(!app.encrypt);
    assert!(app.choose_file(directory.path().to_owned()).is_err());
    Ok(())
}

fn custom() -> Configuration {
    Configuration {
        sources: vec![],
        layout: Layout {
            width: 7,
            height: 11,
            columns: 2,
            rows: 1,
            regions: 2,
        },
        movement: Movement::Switch(Sequence::Repeat(vec![1, 4, 2, 3])),
        start: Sequence::Range(1, 4),
        hops: Sequence::Repeat(vec![7, 3, 4, 1, 2]),
        directions: Sequence::Fixed(4),
        distances: Sequence::Repeat(vec![1, 17, 2, 5, 500]),
        passes: vec![
            Pass::Substitute {
                dictionary: Dictionary::Bytes(vec![b"str".to_vec(), b"ing".to_vec()]),
                selection: Tokenization::Longest,
            },
            Pass::Representations(3),
            Pass::Dummies { one_in: 4 },
            Pass::PadTo(16),
        ],
    }
}

#[test]
fn preset_and_key_are_reusable_without_the_original_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let preset = dir.path().join("custom.json");
    let key_file = dir.path().join("shared.key");
    let copy = dir.path().join("copy.key");
    let key = generate_key()?;
    save(&key_file, key.as_ref())?;
    save(&copy, read_key(&key_file)?.as_ref())?;
    assert!(save(&copy, &[0; 32]).is_err());
    save(&preset, &settings::encode_preset(&custom())?)?;
    let settings = settings::decode_preset(&fs::read(preset)?)?;
    settings.validate()?;
    assert_eq!(settings, custom());
    let original = "string\nGOBLIN\r\n\tø 星 🦊  ";
    let Output::Text(sealed) = transform(Input::Text(original.into()), &key, true, &settings)?
    else {
        panic!()
    };
    assert_eq!(runes::decrypt(&sealed, &key)?, original.as_bytes());
    let Output::Text(plain) = transform(
        Input::Text(sealed),
        &*read_key(&copy)?,
        false,
        &Configuration::default(),
    )?
    else {
        panic!()
    };
    assert_eq!(plain, original);
    Ok(())
}

#[test]
fn binary_file_round_trip_and_failed_decryption_do_not_overwrite_data() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("bytes.bin");
    let message = dir.path().join("bytes.bin.runes");
    let recovered = dir.path().join("recovered.bin");
    let bytes: Vec<u8> = (0..=255).collect();
    fs::write(&source, &bytes)?;
    let file = |from: &Path, to: &Path| Input::File {
        source: from.into(),
        destination: to.into(),
    };
    let config = Configuration::default();
    let key = generate_key()?;
    transform(file(&source, &message), &key, true, &config)?;
    assert!(transform(
        file(&message, &recovered),
        &*generate_key()?,
        false,
        &config
    )
    .is_err());
    assert!(!recovered.exists());
    assert!(transform(file(&message, &source), &key, false, &config).is_err());
    assert_eq!(fs::read(&source)?, bytes);
    transform(file(&message, &recovered), &key, false, &custom())?;
    assert_eq!(fs::read(&recovered)?, bytes);
    assert!(transform(
        Input::Text(fs::read_to_string(&message)?),
        &key,
        false,
        &config
    )
    .is_err());
    Ok(())
}

#[test]
fn invalid_settings_and_changed_ciphertext_are_rejected() -> Result<()> {
    let mut invalid = custom();
    invalid.start = Sequence::Fixed(5);
    assert!(invalid.validate().is_err());
    let key = generate_key()?;
    let mut message = runes::encrypt(b"GOBLIN", &key, &Configuration::default())?;
    message.pop();
    assert!(transform(Input::Text(message), &key, false, &custom()).is_err());
    Ok(())
}
