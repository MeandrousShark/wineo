//! A whole `Message` as one line of text, for the supervisor's report. This
//! is the only place one leaves its process, and it isn't what `--json`
//! shows.

use std::collections::BTreeSet;

use super::message::{Layer, Parts};
use super::{Arg, ENGLISH, Message, Words};

impl Message {
    /// None when it can't be written, as for a path that isn't UTF-8.
    pub(crate) fn encode(&self) -> Option<String> {
        serde_json::to_string(self.parts()).ok()
    }

    /// None when it can't be read. One with anything this wineo doesn't know
    /// in it is its English alone.
    pub(crate) fn decode(line: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(line).ok()?;
        let english = value.get("english")?.as_str()?.to_owned();
        Some(
            serde_json::from_value::<Parts>(value)
                .ok()
                .filter(Parts::is_known)
                .map_or_else(|| english.into(), Self::from_parts),
        )
    }
}

impl Parts {
    /// Whether core's own catalogs have every message in here, taking just
    /// these arguments.
    fn is_known(&self) -> bool {
        self.layers.iter().all(|layer| match layer {
            Layer::Text(text) => text.is_known(),
            Layer::Message(message) => message.is_known(),
        })
    }
}

impl Words {
    fn is_known(&self) -> bool {
        let Self::Named { id, args } = self else {
            return true;
        };
        let names: BTreeSet<String> = args.iter().map(|(name, _)| name.to_string()).collect();
        ENGLISH.arguments(id) == Some(names) && args.iter().all(|(_, arg)| arg.is_known())
    }
}

impl Arg {
    fn is_known(&self) -> bool {
        match self {
            Self::Text(text) => text.0.is_known(),
            Self::Message(message) => message.is_known(),
            Self::List(items) => items.iter().all(Self::is_known),
            Self::Word(_) | Self::Path(_) | Self::Count(_) => true,
        }
    }
}
