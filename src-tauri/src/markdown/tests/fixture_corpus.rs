mod scenarios;

use tempfile::TempDir;
use trunk_fixtures::cases::diff_scenarios;

use super::legibility::Violation;
use scenarios::{markdown_scenarios, violations_of};

const KNOWN_ILLEGIBLE: &[(&str, Violation)] = &[];

#[test]
fn every_fixture_scenario_renders_legibly() {
    trunk_fixtures::isolate();
    let corpus = TempDir::new().unwrap();
    (diff_scenarios::CASE.build)(corpus.path());

    let scenarios = markdown_scenarios(corpus.path());

    let violations: Vec<(&str, Violation)> = scenarios
        .iter()
        .flat_map(|scenario| {
            violations_of(scenario)
                .into_iter()
                .map(|violation| (scenario.subject.as_str(), violation))
        })
        .collect();

    assert!(scenarios.len() >= 14, "{} scenarios", scenarios.len());
    assert_eq!(violations, KNOWN_ILLEGIBLE);
}
