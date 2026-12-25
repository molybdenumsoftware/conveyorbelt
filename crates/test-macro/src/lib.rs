use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::{Item, parse_macro_input, parse_quote};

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
        let Item::Fn(mut test) = item else {
            out.extend(item.into_token_stream());
            continue;
        };

        let orig_block = &test.block;

        let block = parse_quote! {
            {
                test_util::test(async #orig_block);
            }
        };

        test.block = block;
        test.attrs.push(parse_quote!(#[test]));
        test.sig.asyncness = None;
        out.extend(test.into_token_stream());
    }

    out.into()
}
