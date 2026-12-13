mod decode;
mod decoder_frame;
mod entry_names;
mod ident;
mod literal;
mod module;
mod representation;
mod serde_impls;
mod type_model;
mod types;

use crate::compiler::emit::RustCodegenConfig as Config;
pub(crate) use ident::module_ident;
pub(crate) use module::{generate, generate_sources};
pub(crate) use type_model::{TypeContext, TypeModel};

use crate::compiler::analyze::result::ResultSchema;

pub(crate) fn emit_types(schema: ResultSchema<'_>, config: &Config) -> String {
    let model = TypeModel::new(schema);
    emit_model(&model, config)
}

pub(crate) fn emit_model(model: &TypeModel<'_>, config: &Config) -> String {
    types::Emitter::new(model, config).emit()
}
