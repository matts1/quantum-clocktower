use strum::Display;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display)]
pub enum Alignment {
    Good,
    Evil,
}
