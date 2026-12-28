# Spec Delta

## ADDED Requirements

### Requirement: REL-007 A release run of a version tag creates its GitHub release page

After a release run publishes and checks the crate, the run SHALL create the GitHub release page of
the tag. The page SHALL hold the attested `.crate` file. The page SHALL be a pre-release when the
version has a pre-release suffix. The run SHALL create no page for a push to `main`, and no second
page for a tag that has one.

#### Scenario: REL-007.01 Tag run that publishes
- **WHEN** a release run of the tag `v1.2.3` publishes and checks the crate
- **THEN** the release page of `v1.2.3` holds the attested `.crate` file, and the page is not a
  pre-release

#### Scenario: REL-007.02 Tag run of a pre-release version
- **WHEN** a release run of the tag `v1.2.3-rc.1` publishes and checks the crate
- **THEN** the release page of `v1.2.3-rc.1` is a pre-release

#### Scenario: REL-007.03 Repeated run of a tag that has a page
- **WHEN** a release run repeats for a tag that has a release page
- **THEN** the run creates no second page

#### Scenario: REL-007.04 Push to main
- **WHEN** a push adds a commit to `main`
- **THEN** the run creates no release page
