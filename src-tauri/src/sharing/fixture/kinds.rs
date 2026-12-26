use crate::sharing::state::Kind;

pub(in crate::sharing) fn unavailable<const N: usize>(reasons: [&str; N]) -> Kind {
    Kind::Unavailable {
        reasons: reasons.map(str::to_owned).to_vec(),
    }
}

pub(in crate::sharing) fn mapped_to(mapping: &str) -> Kind {
    Kind::BlockedByMapping {
        port: 47801,
        mapping: mapping.to_owned(),
    }
}

pub(in crate::sharing) fn blocked_by(squatter: &str) -> Kind {
    Kind::BlockedBySquatter {
        squatter: squatter.to_owned(),
    }
}

pub(in crate::sharing) fn stopped(why: &str) -> Kind {
    Kind::OnNotAnswering {
        stopped: why.to_owned(),
    }
}
