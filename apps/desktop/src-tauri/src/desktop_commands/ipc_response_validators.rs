use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use specta::{
    datatype::{DataType, Enum, Fields, NamedReferenceType, Primitive, Reference},
    Format, Types,
};
use tauri_specta::BuilderConfiguration;

pub(super) fn render_response_validators(
    configuration: &BuilderConfiguration,
) -> Result<String, io::Error> {
    let shaped = specta_serde::Format
        .map_types(&configuration.types)
        .map_err(|error| super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_RENDER_RESPONSE_VALIDATORS_PROVIDER_1, io::Error::other(error)))?;
    let mut emitter = ZodEmitter {
        types: &shaped,
        named: BTreeMap::new(),
        origins: BTreeMap::new(),
        in_progress: BTreeSet::new(),
    };

    let mut commands = Vec::with_capacity(configuration.commands.len());
    for command in &configuration.commands {
        let response = match command.result() {
            Some(datatype) => {
                let ok = super::command_registry_bindings::extract_std_result(
                    datatype,
                    &configuration.types,
                )
                .map(|(ok, _)| ok)
                .unwrap_or(datatype);
                Some(
                    specta_serde::Format
                        .map_type(&configuration.types, ok)
                        .map_err(|error| super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_RENDER_RESPONSE_VALIDATORS_PROVIDER_2, io::Error::other(error)))?
                        .into_owned(),
                )
            }
            None => None,
        };
        let (name, schema) = match response {
            None => ("undefined".to_string(), "z.undefined()".to_string()),
            Some(DataType::Tuple(tuple)) if tuple.elements.is_empty() => {
                ("undefined".to_string(), "z.undefined()".to_string())
            }
            Some(datatype) => (emitter.response_name(&datatype), emitter.schema(&datatype)?),
        };
        commands.push((command.name(), name, schema));
    }

    let mut output = String::new();
    output.push_str("import { z } from \"zod\";\n");
    output.push_str("import type { FacetsIpcCommandMap } from \"./command-registry\";\n\n");
    for (name, schema) in &emitter.named {
        output.push_str(&format!(
            "const {name}Schema: z.ZodType<unknown> = z.lazy(() => {schema});\n"
        ));
    }
    output.push_str(
        "\nexport type FacetsIpcResponseSchema = { name: string; schema: z.ZodType<unknown> };\n\n",
    );
    output.push_str("export const facetsIpcResponseSchemas = {\n");
    for (command, name, schema) in commands {
        output.push_str(&format!(
            "  {command}: {{ name: \"{name}\", schema: {schema} }},\n"
        ));
    }
    output.push_str("} satisfies Record<keyof FacetsIpcCommandMap, FacetsIpcResponseSchema>;\n");
    Ok(output)
}

struct ZodEmitter<'a> {
    types: &'a Types,
    named: BTreeMap<String, String>,
    origins: BTreeMap<String, String>,
    in_progress: BTreeSet<String>,
}

impl ZodEmitter<'_> {
    fn response_name(&self, datatype: &DataType) -> String {
        match datatype {
            DataType::Reference(Reference::Named(reference)) => self
                .types
                .get(reference)
                .map(|named| named.name.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            DataType::Primitive(primitive) => primitive_name(primitive).to_string(),
            _ => "inline".to_string(),
        }
    }

    fn schema(&mut self, datatype: &DataType) -> Result<String, io::Error> {
        match datatype {
            DataType::Primitive(primitive) => Ok(primitive_schema(primitive).to_string()),
            DataType::Nullable(inner) => {
                Ok(format!("{}.nullable()", self.schema(inner)?))
            }
            DataType::List(list) => {
                let element = self.schema(&list.ty)?;
                Ok(match list.length {
                    Some(length) => format!("z.array({element}).length({length})"),
                    None => format!("z.array({element})"),
                })
            }
            DataType::Map(map) => Ok(format!(
                "z.record({}, {})",
                self.schema(map.key_ty())?,
                self.schema(map.value_ty())?
            )),
            DataType::Tuple(tuple) if tuple.elements.is_empty() => Ok("z.null()".to_string()),
            DataType::Tuple(tuple) => Ok(format!(
                "z.tuple([{}])",
                self.schemas(tuple.elements.iter())?.join(", ")
            )),
            DataType::Intersection(parts) => {
                let mut properties = Vec::new();
                for part in parts {
                    properties.extend(self.object_properties(part)?.ok_or_else(|| {
                        super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_1, io::Error::other("IPC response flattens a non-object type"))
                    })?);
                }
                strict_object(properties)
            }
            DataType::Struct(structure) => self.fields(&structure.fields),
            DataType::Enum(enumeration) => self.enumeration(enumeration),
            DataType::Reference(Reference::Named(reference)) => {
                let named = self.types.get(reference).ok_or_else(|| {
                    super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_2, io::Error::other("IPC response references an unregistered type"))
                })?;
                if named.name == "String"
                    && matches!(&*named.module_path, "alloc::string" | "std::string")
                {
                    return Ok("z.string()".to_string());
                }
                if named.name == "Value" && named.module_path.starts_with("serde_json") {
                    return Ok("z.unknown()".to_string());
                }
                match &reference.inner {
                    NamedReferenceType::Inline { dt, .. } => self.schema(dt),
                    NamedReferenceType::Recursive(_) => Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_3, io::Error::other(format!(
                        "recursive inline IPC response type {}",
                        named.name
                    )))),
                    NamedReferenceType::Reference { generics, .. } if !generics.is_empty() => {
                        Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_4, io::Error::other(format!(
                            "generic IPC response type {} has no zod rendering",
                            named.name
                        ))))
                    }
                    NamedReferenceType::Reference { .. } => {
                        let name = named.name.to_string();
                        let origin = self
                            .origins
                            .entry(name.clone())
                            .or_insert_with(|| named.module_path.to_string());
                        if *origin != named.module_path {
                            return Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_5, io::Error::other(format!(
                                "IPC types {origin}::{name} and {}::{name} share a schema name",
                                named.module_path
                            ))));
                        }
                        if !self.named.contains_key(&name) && self.in_progress.insert(name.clone())
                        {
                            let datatype = named.ty.as_ref().ok_or_else(|| {
                                super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_6, io::Error::other(format!("IPC type {name} has no definition")))
                            })?;
                            let schema = self.schema(datatype)?;
                            self.in_progress.remove(&name);
                            self.named.insert(name.clone(), schema);
                        }
                        Ok(format!("{name}Schema"))
                    }
                }
            }
            DataType::Reference(reference @ Reference::Opaque(_))
                if *reference == specta_typescript::define("Uint8Array") =>
            {
                Ok("z.instanceof(Uint8Array)".to_string())
            }
            DataType::Reference(Reference::Opaque(reference)) => match reference.type_name() {
                "specta_typescript::opaque::Number" => Ok("z.number()".to_string()),
                "specta_typescript::opaque::Unknown" | "specta_typescript::opaque::Any" => {
                    Ok("z.unknown()".to_string())
                }
                "specta_typescript::opaque::Never" => Ok("z.never()".to_string()),
                name if name.contains("serde_json") => Ok("z.unknown()".to_string()),
                name => Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_7, io::Error::other(format!(
                    "opaque IPC response type {name} has no zod rendering"
                )))),
            },
            DataType::Generic(generic) => Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_ZOD_EMITTER_SCHEMA_REFUSED_8, io::Error::other(format!(
                "unresolved generic {} in IPC response",
                generic.name()
            )))),
        }
    }

    fn schemas<'b>(
        &mut self,
        datatypes: impl Iterator<Item = &'b DataType>,
    ) -> Result<Vec<String>, io::Error> {
        datatypes.map(|datatype| self.schema(datatype)).collect()
    }

    fn fields(&mut self, fields: &Fields) -> Result<String, io::Error> {
        match fields {
            Fields::Unit => Ok("z.null()".to_string()),
            Fields::Unnamed(unnamed) => {
                let elements =
                    self.schemas(unnamed.fields.iter().filter_map(|field| field.ty.as_ref()))?;
                Ok(match elements.as_slice() {
                    [single] => single.clone(),
                    _ => format!("z.tuple([{}])", elements.join(", ")),
                })
            }
            Fields::Named(_) => {
                let properties = self.named_properties(fields)?;
                strict_object(properties)
            }
        }
    }

    fn object_properties(
        &mut self,
        datatype: &DataType,
    ) -> Result<Option<Vec<(String, String)>>, io::Error> {
        match datatype {
            DataType::Struct(structure) if matches!(structure.fields, Fields::Named(_)) => {
                Ok(Some(self.named_properties(&structure.fields)?))
            }
            DataType::Intersection(parts) => {
                let mut properties = Vec::new();
                for part in parts {
                    let Some(part) = self.object_properties(part)? else {
                        return Ok(None);
                    };
                    properties.extend(part);
                }
                Ok(Some(properties))
            }
            DataType::Reference(Reference::Named(reference)) => {
                let Some(named) = self.types.get(reference) else {
                    return Ok(None);
                };
                match &reference.inner {
                    NamedReferenceType::Inline { dt, .. } => self.object_properties(dt),
                    NamedReferenceType::Reference { generics, .. } if generics.is_empty() => {
                        match named.ty.as_ref() {
                            Some(datatype) => self.object_properties(datatype),
                            None => Ok(None),
                        }
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn named_properties(&mut self, fields: &Fields) -> Result<Vec<(String, String)>, io::Error> {
        let Fields::Named(named) = fields else {
            return Ok(Vec::new());
        };
        let mut properties = Vec::with_capacity(named.fields.len());
        for (key, field) in &named.fields {
            let Some(datatype) = field.ty.as_ref() else {
                continue;
            };
            let mut schema = self.schema(datatype)?;
            if field.optional {
                schema.push_str(".optional()");
            }
            properties.push((key.to_string(), schema));
        }
        Ok(properties)
    }

    fn enumeration(&mut self, enumeration: &Enum) -> Result<String, io::Error> {
        let mut variants = Vec::new();
        for (name, variant) in enumeration
            .variants
            .iter()
            .filter(|(_, variant)| !variant.skip)
        {
            variants.push(match &variant.fields {
                Fields::Unit if !name.is_empty() => format!("z.literal({})", json_string(name)?),
                fields => self.fields(fields)?,
            });
        }
        Ok(match variants.as_slice() {
            [] => "z.never()".to_string(),
            [single] => single.clone(),
            _ => format!("z.union([{}])", variants.join(", ")),
        })
    }
}

fn strict_object(properties: Vec<(String, String)>) -> Result<String, io::Error> {
    let mut seen = BTreeSet::new();
    let mut rendered = Vec::with_capacity(properties.len());
    for (key, schema) in properties {
        if !seen.insert(key.clone()) {
            return Err(super::command_registry_bindings::command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_STRICT_OBJECT_REFUSED_1, io::Error::other(format!(
                "IPC response flattens duplicate key {key}"
            ))));
        }
        rendered.push(format!("{}: {schema}", json_string(&key)?));
    }
    Ok(format!("z.strictObject({{ {} }})", rendered.join(", ")))
}

fn primitive_schema(primitive: &Primitive) -> &'static str {
    match primitive {
        Primitive::bool => "z.boolean()",
        Primitive::char | Primitive::str => "z.string()",
        Primitive::i8
        | Primitive::i16
        | Primitive::i32
        | Primitive::i64
        | Primitive::i128
        | Primitive::isize => "z.number().int()",
        Primitive::u8
        | Primitive::u16
        | Primitive::u32
        | Primitive::u64
        | Primitive::u128
        | Primitive::usize => "z.number().int().nonnegative()",
        Primitive::f16 | Primitive::f32 | Primitive::f64 | Primitive::f128 => "z.number()",
    }
}

fn primitive_name(primitive: &Primitive) -> &'static str {
    match primitive {
        Primitive::bool => "boolean",
        Primitive::char | Primitive::str => "string",
        _ => "number",
    }
}

fn json_string(value: &str) -> Result<String, io::Error> {
    serde_json::to_string(value).map_err(|error| {
        super::command_registry_bindings::command_registry_failure(
            facets_runtime::RuntimeDiagnosticErrorClass::RESPONSE_VALIDATORS_JSON_STRING_PROVIDER_1,
            io::Error::other(error),
        )
    })
}
