//! Derive macros for `sqlx-admin`.
//!
//! [`AdminResource`] turns a record struct into a resource description: the
//! table name and column list as associated constants. It is re-exported by
//! the umbrella crate behind its `macros` feature.

use proc_macro::TokenStream;
use quote::quote;
use syn::{Data, DeriveInput, parse_macro_input};

/// Derives `TABLE_NAME` (the struct name in snake case) and `COLUMNS` (the
/// named fields in declaration order) for a record struct.
///
/// Tuple, unit and enum inputs get an empty `COLUMNS`.
///
/// # Examples
///
/// ```
/// use sqlx_admin_macros::AdminResource;
///
/// #[derive(AdminResource)]
/// struct UserProfile {
///     id: i64,
///     email: String,
/// }
///
/// assert_eq!(UserProfile::TABLE_NAME, "user_profile");
/// assert_eq!(UserProfile::COLUMNS, ["id", "email"]);
/// ```
#[proc_macro_derive(AdminResource)]
pub fn derive_admin_resource(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let table = snake_case(&name.to_string());
    let columns = match input.data {
        Data::Struct(data) => data
            .fields
            .iter()
            .filter_map(|field| field.ident.as_ref().map(ToString::to_string))
            .collect::<Vec<_>>(),
        Data::Enum(_) | Data::Union(_) => Vec::new(),
    };
    quote! {
        impl #name {
            /// The table this resource maps to.
            pub const TABLE_NAME: &'static str = #table;
            /// The column names of the struct fields, in declaration order.
            pub const COLUMNS: &'static [&'static str] = &[#(#columns),*];
        }
    }
    .into()
}

/// `UserProfile` -> `user_profile`.
fn snake_case(name: &str) -> String {
    let mut snake = String::with_capacity(name.len());
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() {
            if index > 0 {
                snake.push('_');
            }
            snake.extend(character.to_lowercase());
        } else {
            snake.push(character);
        }
    }
    snake
}
