use proc_macro2::TokenStream;
use quote::{ToTokens, format_ident, quote};
use syn::{Item, parse_macro_input};

#[proc_macro_attribute]
pub fn apply(
    _attr: proc_macro::TokenStream,
    item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    let Item::Mod(module) = parse_macro_input!(item as Item) else {
        panic!("must be a module");
    };

    let (_brace, contents) = module.content.expect("non empty module");

    let mut out = TokenStream::new();

    for item in contents {
        let Item::Fn(mut orig) = item else {
            out.extend(item.into_token_stream());
            continue;
        };

        if orig.attrs.is_empty() {
            out.extend(orig.into_token_stream());
            continue;
        }

        let orig_ident = orig.sig.ident;
        let suffixed_ident = format_ident!("{}_orig", orig_ident);
        orig.sig.ident = suffixed_ident.clone();
        orig.attrs.clear();

        let wrapper = quote! {
            #[tokio::test]
            async fn #orig_ident() {
                test_util::timeout((#suffixed_ident)()).await;
            }
        };

        out.extend(wrapper);
        out.extend(orig.into_token_stream());
    }

    out.into()
}
