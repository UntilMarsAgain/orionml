//! Built-in call template implementations.
//!
//! Call blocks (`::name`, optionally with an indented body) invoke
//! templates during expansion. This module is the home of the built-in
//! template implementations: the block expander ([`crate::expand`]) will
//! dispatch call blocks to them by name.
//!
//! Status: not implemented yet -- how call blocks expand (and therefore
//! how templates are looked up and invoked) is still awaiting design.
