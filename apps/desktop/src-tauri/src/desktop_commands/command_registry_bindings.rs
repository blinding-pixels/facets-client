use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use facets_ipc::IpcWireFormat;
use specta::{
    datatype::{DataType, NamedDataType, NamedReferenceType, Primitive, Reference},
    Types,
};
use specta_typescript::Typescript;
use tauri::Wry;
use tauri_specta::{Builder as SpectaBuilder, BuilderConfiguration, LanguageExt};

#[derive(Clone, Copy)]
struct CommandMapExporter {
    check: bool,
}

impl LanguageExt for CommandMapExporter {
    type Error = io::Error;

    fn export(self, configuration: &BuilderConfiguration, path: &Path) -> Result<(), Self::Error> {
        reject_unregistered_command_dtos(&configuration.types)?;
        reject_orphan_dto_declarations(&ipc_source_roots())?;
        let validators_path = path.with_file_name(RESPONSE_VALIDATORS_FILE);
        for (path, generated) in [
            (path, render_command_map(configuration)?),
            (
                validators_path.as_path(),
                super::ipc_response_validators::render_response_validators(configuration)?,
            ),
        ] {
            write_or_check_generated(path, &generated, self.check)?;
        }
        Ok(())
    }
}

const RESPONSE_VALIDATORS_FILE: &str = "validators.ts";

fn write_or_check_generated(path: &Path, generated: &str, check: bool) -> Result<(), io::Error> {
    if check {
        let committed = fs::read_to_string(path).map_err(|error| {
            command_registry_failure(
                facets_runtime::IoFailureSite::BindingsGeneratedRead.class(error.kind()),
                error,
            )
        })?;
        if committed != generated {
            return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_WRITE_OR_CHECK_GENERATED_REFUSED_1, io::Error::new(
                io::ErrorKind::InvalidData,
                "command bindings are stale; run npm run ipc:types:generate",
            )));
        }
        println!("command-registry-bindings-verified");
        return Ok(());
    }

    fs::write(path, generated).map_err(|error| {
        command_registry_failure(
            facets_runtime::IoFailureSite::BindingsGeneratedWrite.class(error.kind()),
            error,
        )
    })?;
    println!("command-registry-bindings-written");
    Ok(())
}

fn render_command_map(configuration: &BuilderConfiguration) -> Result<String, io::Error> {
    if !configuration.dangerously_cast_bigints_to_number || !configuration.disable_serde_phases {
        return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_RENDER_COMMAND_MAP_REFUSED_1, io::Error::new(
            io::ErrorKind::InvalidData,
            "the command registry must apply both binding F3 format rulings",
        )));
    }

    let mut imports = BTreeSet::new();
    let mut commands = Vec::with_capacity(configuration.commands.len());
    for command in &configuration.commands {
        let request = if command.args().is_empty() {
            "undefined".to_string()
        } else {
            let fields = command
                .args()
                .iter()
                .map(|(name, datatype)| {
                    let (optional, datatype) = match datatype {
                        DataType::Nullable(inner) => (true, &**inner),
                        datatype => (false, datatype),
                    };
                    let datatype = render_command_datatype(configuration, datatype)?;
                    collect_import_names(&datatype, &mut imports);
                    Ok(format!(
                        "{}{}: {datatype}",
                        lower_camel_case(name),
                        if optional { "?" } else { "" }
                    ))
                })
                .collect::<Result<Vec<_>, io::Error>>()?;
            format!("{{ {} }}", fields.join("; "))
        };
        let response = command
            .result()
            .map(|datatype| {
                let datatype = extract_std_result(datatype, &configuration.types)
                    .map(|(ok, _)| ok)
                    .unwrap_or(datatype);
                render_command_datatype(configuration, datatype)
            })
            .transpose()?
            .unwrap_or_else(|| "undefined".to_string());
        collect_import_names(&response, &mut imports);
        commands.push((command.name(), request, response));
    }

    let family_names = type_names(&facets_ipc_bindings::registered_types());
    let declared_here = desktop_declared_type_names(&family_names);
    let desktop_owned = render_desktop_owned_types(&declared_here)?;
    let mut desktop_owned_references = BTreeSet::new();
    collect_import_names(&desktop_owned, &mut desktop_owned_references);
    imports.extend(
        desktop_owned_references
            .into_iter()
            .filter(|name| family_names.contains(name)),
    );
    for name in &declared_here {
        imports.remove(name);
    }
    imports.remove("Array");
    imports.remove("Record");

    let mut output = String::new();
    if !imports.is_empty() {
        output.push_str("import type {\n");
        for name in imports {
            output.push_str("  ");
            output.push_str(&name);
            output.push_str(",\n");
        }
        output.push_str("} from \"../index\";\n\n");
    }
    output.push_str(&desktop_owned);
    output.push_str("\nexport interface FacetsIpcCommandMap {\n");
    for (name, request, response) in commands {
        output.push_str("  ");
        output.push_str(name);
        output.push_str(": {\n    request: ");
        output.push_str(&request);
        output.push_str(";\n    response: ");
        output.push_str(&response);
        output.push_str(";\n  };\n");
    }
    output.push_str("}\n");
    Ok(output)
}

fn desktop_owned_types() -> Types {
    let mut types = Types::default();
    types
        .register_mut::<super::feedback::FeedbackKindDto>()
        .register_mut::<super::feedback::FeedbackSendRequestDto>()
        .register_mut::<super::feedback::FeedbackSendResultDto>()
        .register_mut::<super::backup::DataBackupCloudCreateResponseDto>()
        .register_mut::<super::backup::DataBackupCloudCreateStateDto>()
        .register_mut::<facets_ipc::DataBackupCloudStateDto>()
        .register_mut::<facets_ipc::DataBackupCloudStatusDto>()
        .register_mut::<super::backup::DataBackupLocalFileResponseDto>()
        .register_mut::<super::backup::DataBackupLocalFileStatusDto>()
        .register_mut::<super::backup::DataBackupRestoreResponseDto>()
        .register_mut::<super::backup::DataBackupRestoreStatusDto>()
        .register_mut::<facets_ipc::RestoreCloudDataBackupRequestDto>()
        .register_mut::<facets_ipc::QueryUpcomingRemindersResponseDto>()
        .register_mut::<facets_ipc::UpcomingReminderDto>()
        .register_mut::<facets_ipc::AlertCategoryDto>()
        .register_mut::<facets_ipc::AlertActionDto>()
        .register_mut::<facets_ipc::AlertResponseDto>()
        .register_mut::<facets_ipc::SpaceOperationalDayRequestDto>()
        .register_mut::<facets_ipc::SpaceOperationalDayRangeDto>()
        .register_mut::<facets_ipc::SpaceOperationalDaysDto>()
        .register_mut::<facets_ipc::SpaceOperationalDateDto>()
        .register_mut::<facets_ipc::SpaceOperationalDayItemDto>()
        .register_mut::<facets_ipc::SpaceOperationalDayItemKindDto>()
        .register_mut::<facets_ipc::SpaceOperationalItemStateDto>()
        .register_mut::<facets_ipc::SpaceOperationalRelativeDayDto>()
        .register_mut::<super::capture_apply::CaptureApplyResultResponseDto>()
        .register_mut::<super::shell_search::MenuShortcutsRequestDto>()
        .register_mut::<facets_ipc::DiagnosticsStatusDto>()
        .register_mut::<facets_ipc::WebDiagnosticEventDto>()
        .register_mut::<facets_ipc::ProblemReportRequestDto>()
        .register_mut::<facets_ipc::ProblemReportBundleDto>()
        .register_mut::<facets_ipc::ProblemReportExportErrorDto>()
        .register_mut::<facets_ipc::DocumentFileStatusDto>()
        .register_mut::<facets_ipc::ExportDocumentRequestDto>()
        .register_mut::<facets_ipc::ExportDocumentContentDto>()
        .register_mut::<facets_ipc::ExportDocumentAttachmentDto>()
        .register_mut::<facets_ipc::ExportDocumentRenditionDto>()
        .register_mut::<facets_ipc::ExportDocumentBlockDto>()
        .register_mut::<facets_ipc::ExportDocumentBlockKindDto>()
        .register_mut::<facets_ipc::ExportDocumentListPlaceDto>()
        .register_mut::<facets_ipc::ExportDocumentRunDto>()
        .register_mut::<facets_ipc::ExportDocumentResponseDto>()
        .register_mut::<facets_ipc::ImportDocumentMarkdownResponseDto>();
    types
}

fn type_names(types: &Types) -> BTreeSet<String> {
    types
        .into_unsorted_iter()
        .map(|named| named.name.to_string())
        .collect()
}

fn declaration_identity(named: &NamedDataType) -> String {
    format!("{}::{}", named.module_path, named.name)
}

pub(super) fn reject_unregistered_command_dtos(reachable: &Types) -> Result<(), io::Error> {
    let registered = registered_binding_declarations();
    let unregistered: BTreeSet<String> = reachable
        .into_unsorted_iter()
        .filter(|named| named.name.ends_with("Dto"))
        .map(declaration_identity)
        .filter(|identity| !registered.contains(identity))
        .collect();
    if unregistered.is_empty() {
        return Ok(());
    }
    Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_REJECT_UNREGISTERED_COMMAND_DTOS_REFUSED_1, io::Error::new(
        io::ErrorKind::InvalidData,
        format!(
            "command-reachable DTOs missing from the IPC binding registry: {}",
            unregistered.into_iter().collect::<Vec<_>>().join(", ")
        ),
    )))
}

fn desktop_declared_type_names(family_names: &BTreeSet<String>) -> BTreeSet<String> {
    type_names(&desktop_owned_types())
        .into_iter()
        .filter(|name| !family_names.contains(name))
        .collect()
}

fn registered_binding_declarations() -> BTreeSet<String> {
    let families = facets_ipc_bindings::registered_types();
    let desktop_owned = desktop_owned_types();
    families
        .into_unsorted_iter()
        .chain(desktop_owned.into_unsorted_iter())
        .map(declaration_identity)
        .collect()
}

pub(super) fn ipc_source_roots() -> [(PathBuf, &'static str); 2] {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        (manifest.join("src"), "facets_desktop"),
        (
            manifest.join("../../../crates/facets-ipc/src"),
            "facets_ipc",
        ),
    ]
}

pub(super) fn reject_orphan_dto_declarations(
    source_roots: &[(PathBuf, &str)],
) -> Result<(), io::Error> {
    let registered = registered_binding_declarations();
    let source_modules = binding_source_module_identities()?;
    let mut orphans = BTreeSet::new();
    for (root, crate_name) in source_roots {
        for source in rust_source_files(root)? {
            let module = source_module_path(root, crate_name, &source, &source_modules)?;
            let text = fs::read_to_string(&source).map_err(|error| {
                command_registry_failure(
                    facets_runtime::IoFailureSite::BindingsRustSourceRead.class(error.kind()),
                    error,
                )
            })?;
            for declaration in dto_declarations(&text) {
                let identity = format!("{module}::{}", declaration.name);
                let emitted = match &declaration.alias_target {
                    Some(target) => resolve_alias_target(crate_name, &module, target),
                    None => identity.clone(),
                };
                if !registered.contains(&emitted) {
                    orphans.insert(identity);
                }
            }
        }
    }
    if orphans.is_empty() {
        return Ok(());
    }
    Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_REJECT_ORPHAN_DTO_DECLARATIONS_REFUSED_1, io::Error::new(
        io::ErrorKind::InvalidData,
        format!(
            "declared DTOs missing from the IPC binding registry: {}",
            orphans.into_iter().collect::<Vec<_>>().join(", ")
        ),
    )))
}

fn binding_source_module_identities() -> Result<BTreeMap<PathBuf, BTreeSet<String>>, io::Error> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../../..");
    let families = facets_ipc_bindings::registered_types();
    let desktop_owned = desktop_owned_types();
    let mut modules: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for named in families
        .into_unsorted_iter()
        .chain(desktop_owned.into_unsorted_iter())
    {
        if !named.module_path.starts_with("facets_desktop::")
            && !named.module_path.starts_with("facets_ipc::")
        {
            continue;
        }
        let location = Path::new(named.location.file());
        let candidates: BTreeSet<PathBuf> = [
            workspace.join(location),
            manifest.join(location),
            workspace.join("crates/facets-ipc").join(location),
        ]
        .into_iter()
        .filter(|path| path.is_file())
        .map(|source| {
            fs::canonicalize(source).map_err(|error| {
                command_registry_failure(
                    facets_runtime::IoFailureSite::BindingsSourceCandidateCanonicalize
                        .class(error.kind()),
                    error,
                )
            })
        })
        .collect::<Result<_, _>>()?;
        if candidates.len() != 1 {
            return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_BINDING_SOURCE_MODULE_IDENTITIES_REFUSED_1, io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "binding source location is missing or ambiguous: {} at {}",
                    declaration_identity(named),
                    location.display()
                ),
            )));
        }
        let source = candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("bindings-source-location-missing"));
        modules
            .entry(source)
            .or_default()
            .insert(named.module_path.to_string());
    }
    Ok(modules)
}

pub(super) fn source_module_path(
    root: &Path,
    crate_name: &str,
    source: &Path,
    source_modules: &BTreeMap<PathBuf, BTreeSet<String>>,
) -> Result<String, io::Error> {
    let relative = source.strip_prefix(root).map_err(|error| {
        command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_1, io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} is outside {}: {error}",
                source.display(),
                root.display()
            ),
        ))
    })?;
    if let Some(modules) = source_modules.get(&fs::canonicalize(source).map_err(|error| {
        command_registry_failure(
            facets_runtime::IoFailureSite::BindingsModuleSourceCanonicalize.class(error.kind()),
            error,
        )
    })?) {
        let expected_prefix = format!("{crate_name}::");
        if modules.len() != 1
            || !modules
                .iter()
                .all(|module| module.starts_with(&expected_prefix))
        {
            return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_2, io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "binding module identity is ambiguous for {}: {modules:?}",
                    source.display()
                ),
            )));
        }
        return Ok(modules
            .iter()
            .next()
            .unwrap_or_else(|| panic!("bindings-module-identity-missing"))
            .clone());
    }
    let mut module = vec![crate_name.to_string()];
    module.extend(
        relative
            .with_extension("")
            .components()
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .filter(|segment| !matches!(segment.as_str(), "lib" | "main" | "mod")),
    );
    let identity = module.join("::");
    let canonical_root = fs::canonicalize(root).map_err(|error| {
        command_registry_failure(
            facets_runtime::IoFailureSite::BindingsModuleRootCanonicalize.class(error.kind()),
            error,
        )
    })?;
    if source_modules
        .iter()
        .any(|(path, modules)| path.starts_with(&canonical_root) && modules.contains(&identity))
    {
        return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_SOURCE_MODULE_PATH_REFUSED_3, io::Error::new(
            io::ErrorKind::InvalidData,
            format!("binding module identity already belongs to another source file: {identity}"),
        )));
    }
    Ok(identity)
}

fn resolve_alias_target(crate_name: &str, module: &str, target: &str) -> String {
    let mut segments = target.split("::").map(str::trim);
    let mut resolved: Vec<&str> = match segments.clone().next() {
        Some("crate") => {
            segments.next();
            vec![crate_name]
        }
        Some("self" | "super") => module.split("::").collect(),
        _ if !target.contains("::") => module.split("::").collect(),
        _ => Vec::new(),
    };
    for segment in segments {
        match segment {
            "self" => {}
            "super" => {
                resolved.pop();
            }
            segment => resolved.push(segment),
        }
    }
    resolved.join("::")
}

fn rust_source_files(root: &Path) -> Result<Vec<PathBuf>, io::Error> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(|error| {
            command_registry_failure(
                facets_runtime::IoFailureSite::BindingsSourceDirRead.class(error.kind()),
                error,
            )
        })? {
            let path = entry
                .map_err(|error| {
                    command_registry_failure(
                        facets_runtime::IoFailureSite::BindingsSourceEntryRead.class(error.kind()),
                        error,
                    )
                })?
                .path();
            if path.file_stem().is_some_and(|stem| stem == "tests") {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    Ok(files)
}

struct DtoDeclaration {
    name: String,
    alias_target: Option<String>,
}

fn dto_declarations(text: &str) -> Vec<DtoDeclaration> {
    let mut declarations = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let item = strip_visibility(line.trim_start());
        let Some((keyword, rest)) = ["struct ", "enum ", "type "]
            .into_iter()
            .find_map(|keyword| item.strip_prefix(keyword).map(|rest| (keyword, rest)))
        else {
            continue;
        };
        let name = leading_identifier(rest);
        if !name.ends_with("Dto") {
            continue;
        }
        let alias_target = (keyword == "type ").then(|| {
            let declaration = &text[line_start..];
            let declaration = &declaration[..declaration.find(';').unwrap_or(declaration.len())];
            let target = declaration
                .split_once('=')
                .map_or("", |(_, target)| target.trim());
            target
                .split('<')
                .next()
                .unwrap_or_default()
                .trim()
                .to_string()
        });
        declarations.push(DtoDeclaration {
            name: name.to_string(),
            alias_target,
        });
    }
    declarations
}

fn strip_visibility(item: &str) -> &str {
    let Some(rest) = item.strip_prefix("pub") else {
        return item;
    };
    let rest = match rest.strip_prefix('(') {
        Some(scoped) => scoped.split_once(')').map_or(scoped, |(_, rest)| rest),
        None => rest,
    };
    rest.trim_start()
}

fn leading_identifier(text: &str) -> &str {
    let end = text
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

fn render_desktop_owned_types(declared_here: &BTreeSet<String>) -> Result<String, io::Error> {
    let types = desktop_owned_types();
    let exporter = Typescript::default();
    let rendered = Typescript::export(&exporter, &types, IpcWireFormat::ruled())
        .map_err(|error| command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_RENDER_DESKTOP_OWNED_TYPES_PROVIDER_1, io::Error::other(error)))?;
    let declarations: String = rendered
        .find("export type ")
        .map_or("", |start| &rendered[start..])
        .split_inclusive("\n\n")
        .filter(|declaration| {
            declaration
                .strip_prefix("export type ")
                .is_some_and(|rest| declared_here.contains(leading_identifier(rest)))
        })
        .collect();
    if declarations.is_empty() {
        return Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_RENDER_DESKTOP_OWNED_TYPES_REFUSED_1, io::Error::other(
            "desktop-owned bindings were not generated",
        )));
    }
    Ok(declarations)
}

fn render_command_datatype(
    configuration: &BuilderConfiguration,
    datatype: &DataType,
) -> Result<String, io::Error> {
    match datatype {
        DataType::Primitive(primitive) => Ok(match primitive {
            Primitive::bool => "boolean",
            Primitive::char | Primitive::str => "string",
            Primitive::i8
            | Primitive::i16
            | Primitive::i32
            | Primitive::i64
            | Primitive::i128
            | Primitive::isize
            | Primitive::u8
            | Primitive::u16
            | Primitive::u32
            | Primitive::u64
            | Primitive::u128
            | Primitive::usize
            | Primitive::f16
            | Primitive::f32
            | Primitive::f64
            | Primitive::f128 => "number",
        }
        .to_string()),
        DataType::List(list) => Ok(format!(
            "{}[]",
            render_command_datatype(configuration, &list.ty)?
        )),
        DataType::Map(map) => Ok(format!(
            "Record<{}, {}>",
            render_command_datatype(configuration, map.key_ty())?,
            render_command_datatype(configuration, map.value_ty())?
        )),
        DataType::Tuple(tuple) => Ok(format!(
            "[{}]",
            tuple
                .elements
                .iter()
                .map(|element| render_command_datatype(configuration, element))
                .collect::<Result<Vec<_>, _>>()?
                .join(", ")
        )),
        DataType::Nullable(inner) => Ok(format!(
            "{} | null",
            render_command_datatype(configuration, inner)?
        )),
        DataType::Intersection(parts) => Ok(parts
            .iter()
            .map(|part| render_command_datatype(configuration, part))
            .collect::<Result<Vec<_>, _>>()?
            .join(" & ")),
        DataType::Generic(generic) => Ok(generic.name().to_string()),
        DataType::Reference(Reference::Named(reference)) => {
            let named = configuration
                .types
                .get(reference)
                .ok_or_else(|| command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_RENDER_COMMAND_DATATYPE_REFUSED_1, io::Error::other("command type reference is not registered")))?;
            if named.name == "String"
                && matches!(&*named.module_path, "alloc::string" | "std::string")
            {
                return Ok("string".to_string());
            }
            if named.name == "Value" && named.module_path.starts_with("serde_json") {
                return Ok("unknown".to_string());
            }
            let generics = match &reference.inner {
                NamedReferenceType::Reference { generics, .. } => generics,
                NamedReferenceType::Inline { .. } | NamedReferenceType::Recursive(_) => {
                    return Ok(named.name.to_string());
                }
            };
            if generics.is_empty() {
                return Ok(named.name.to_string());
            }
            Ok(format!(
                "{}<{}>",
                named.name,
                generics
                    .iter()
                    .map(|(_, datatype)| render_command_datatype(configuration, datatype))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ")
            ))
        }
        DataType::Reference(Reference::Opaque(reference)) => {
            let name = reference.type_name();
            if name.contains("serde_json") || name == "Value" {
                Ok("unknown".to_string())
            } else {
                Ok(name.to_string())
            }
        }
        DataType::Struct(_) | DataType::Enum(_) => Err(command_registry_failure(facets_runtime::RuntimeDiagnosticErrorClass::COMMAND_BINDINGS_RENDER_COMMAND_DATATYPE_REFUSED_2, io::Error::other(
            "unexpected anonymous command signature type",
        ))),
    }
}

pub(super) fn extract_std_result<'a>(
    datatype: &'a DataType,
    types: &'a Types,
) -> Option<(&'a DataType, &'a DataType)> {
    if let DataType::Reference(Reference::Named(reference)) = datatype {
        if let Some(named) = types.get(reference) {
            if named.name == "Result"
                && matches!(&*named.module_path, "std::result" | "core::result")
            {
                if let NamedReferenceType::Reference { generics, .. } = &reference.inner {
                    if let [(_, ok), (_, error), ..] = generics.as_slice() {
                        return Some((ok, error));
                    }
                }
            }
        }
    }
    None
}

fn lower_camel_case(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut uppercase_next = false;
    for character in value.chars() {
        if character == '_' {
            uppercase_next = true;
        } else if uppercase_next {
            output.extend(character.to_uppercase());
            uppercase_next = false;
        } else {
            output.push(character);
        }
    }
    output
}

fn collect_import_names(datatype: &str, imports: &mut BTreeSet<String>) {
    let mut token = String::new();
    let flush = |token: &mut String, imports: &mut BTreeSet<String>| {
        if token.starts_with(|character: char| character.is_ascii_uppercase()) {
            imports.insert(std::mem::take(token));
        } else {
            token.clear();
        }
    };
    for character in datatype.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            token.push(character);
        } else {
            flush(&mut token, imports);
        }
    }
    flush(&mut token, imports);
}

fn command_map_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../packages/contracts/src/generated/command-registry.ts")
}

pub(super) fn export_command_registry(
    collect_command_registry: fn() -> SpectaBuilder<Wry>,
    check: bool,
) {
    export_command_registry_to(collect_command_registry, command_map_path(), check)
        .unwrap_or_else(|_error| panic!("bindings-export-failed"));
}

pub(super) fn export_command_registry_to(
    collect_command_registry: fn() -> SpectaBuilder<Wry>,
    path: PathBuf,
    check: bool,
) -> Result<(), io::Error> {
    std::thread::Builder::new()
        .name("facets-ipc-command-export".to_string())
        .stack_size(128 * 1024 * 1024)
        .spawn(move || collect_command_registry().export(CommandMapExporter { check }, path))
        .unwrap_or_else(|error| {
            facets_runtime::IoFailureSite::BindingsExportThreadSpawn
                .class(error.kind())
                .write_diagnostic_to_stderr();
            panic!("bindings-export-thread-spawn-failed");
        })
        .join()
        .unwrap_or_else(|_panic| panic!("bindings-export-thread-panicked"))
}

pub(super) fn command_registry_failure(
    cause: facets_runtime::RuntimeDiagnosticErrorClass,
    error: io::Error,
) -> io::Error {
    cause.write_diagnostic_to_stderr();
    error
}
