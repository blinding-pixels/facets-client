use std::borrow::Cow;

use specta::{
    datatype::{DataType, Primitive},
    Format, FormatError, Type, Types,
};
use specta_util::Remapper;

#[derive(Clone)]
pub struct IpcWireFormat {
    integer_remapper: Remapper,
}

impl IpcWireFormat {
    pub fn ruled() -> Self {
        let number = <specta_typescript::Number as Type>::definition(&mut Types::default());
        let integer_remapper = Remapper::new()
            .rule(Primitive::usize.into(), number.clone())
            .rule(Primitive::isize.into(), number.clone())
            .rule(Primitive::u64.into(), number.clone())
            .rule(Primitive::i64.into(), number.clone())
            .rule(Primitive::u128.into(), number.clone())
            .rule(Primitive::i128.into(), number);
        Self { integer_remapper }
    }
}

impl Format for IpcWireFormat {
    fn map_types(&'_ self, types: &Types) -> Result<Cow<'_, Types>, FormatError> {
        let types = specta_serde::Format.map_types(types)?;
        Ok(Cow::Owned(
            self.integer_remapper.remap_types(types.into_owned()),
        ))
    }

    fn map_type(
        &'_ self,
        types: &Types,
        datatype: &DataType,
    ) -> Result<Cow<'_, DataType>, FormatError> {
        let datatype = specta_serde::Format.map_type(types, datatype)?;
        Ok(Cow::Owned(
            self.integer_remapper.remap_dt(datatype.into_owned()),
        ))
    }
}

pub struct YdocStateBytes;

impl Type for YdocStateBytes {
    fn definition(_: &mut Types) -> DataType {
        specta_typescript::define("Uint8Array").into()
    }
}
