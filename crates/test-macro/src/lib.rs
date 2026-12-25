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

        let orig_ident = orig.sig.ident;
        let orig_attrs = std::mem::take(&mut orig.attrs);
        let suffixed_ident = format_ident!("{}_orig", orig_ident);
        orig.sig.ident = suffixed_ident.clone();

        let wrapper = quote! {
            #(#orig_attrs)*
            #[test]
            fn #orig_ident() {
                test_util::test(#suffixed_ident);
            }
        };

        out.extend(wrapper);

        let orig = quote! {
            #[allow(dead_code)]
            #orig
        };
        out.extend(orig);
    }

    out.into()
}
