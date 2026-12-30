use super::*;

#[test]
fn repeated_projection_restores_explicit_flags_and_keeps_host_and_instance_separate() {
    let effect = &oxitone_mixer::builtin_effect_plugins()[0];
    let mut details = crate::plugin::plot::tests::details(effect.descriptor().clone());
    let p = details.parameters.remove(0);
    let mut host = p.clone();
    host.host = true;
    host.value = 0.7;
    host.explicit = true;
    let mut params = [p.clone(), host];
    let edit = |identity: &str, host: bool, value: f64| Change {
        identity: identity.to_owned(),
        host,
        parameter: p.spec.id.clone(),
        before: -1.,
        value,
    };
    let mut projection = Projection::default();
    projection.apply(
        &mut params,
        "first",
        &[
            edit("first", false, 0.55),
            edit("first", false, 0.42),
            edit("second", false, 0.2),
            edit("first", true, 0.44),
        ],
    );
    assert!(projection.active());
    assert_eq!((params[0].value, params[0].explicit), (0.42, true));
    assert_eq!((params[1].value, params[1].explicit), (0.44, true));
    projection.restore(&mut params);
    assert!(!projection.active());
    assert_eq!((params[0].value, params[0].explicit), (p.value, false));
    assert_eq!((params[1].value, params[1].explicit), (0.7, true));
}
