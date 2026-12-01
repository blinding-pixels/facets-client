#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableStore;

macro_rules! fail_closed_store_trait {
    (
        $(#[$trait_attr:meta])*
        pub trait $trait_name:ident $(: $supertrait:ident $(+ $more_supertrait:ident)*)? {
            $($trait_body:tt)*
        }
    ) => {
        $(#[$trait_attr])*
        pub trait $trait_name $(: $supertrait $(+ $more_supertrait)*)? {
            $($trait_body)*
        }

        $crate::store_traits::unavailable_store::fail_closed_store_trait!(
            @impl $trait_name [$(#[$trait_attr])*] [] $($trait_body)*
        );
    };
    (
        @impl $trait_name:ident [$($impl_attr:tt)*] [$($impl_fn:tt)*]
        $(#[$fn_attr:meta])*
        fn $fn_name:ident(&mut self $(, $arg:ident : $arg_ty:ty)* $(,)?) -> $ret:ty;
        $($rest:tt)*
    ) => {
        $crate::store_traits::unavailable_store::fail_closed_store_trait!(
            @impl $trait_name [$($impl_attr)*] [
                $($impl_fn)*
                $(#[$fn_attr])*
                fn $fn_name(&mut self $(, _: $arg_ty)*) -> $ret {
                    Err($crate::StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None }.into())
                }
            ] $($rest)*
        );
    };
    (
        @impl $trait_name:ident [$($impl_attr:tt)*] [$($impl_fn:tt)*]
        $(#[$fn_attr:meta])*
        fn $fn_name:ident(&mut self $(, $arg:ident : $arg_ty:ty)* $(,)?) -> $ret:ty
        $(where Self: Sized $(,)?)? $provided:block
        $($rest:tt)*
    ) => {
        $crate::store_traits::unavailable_store::fail_closed_store_trait!(
            @impl $trait_name [$($impl_attr)*] [$($impl_fn)*] $($rest)*
        );
    };
    (@impl $trait_name:ident [$($impl_attr:tt)*] [$($impl_fn:tt)*]) => {
        $($impl_attr)*
        impl $trait_name for $crate::UnavailableStore {
            $($impl_fn)*
        }
    };
}

pub(crate) use fail_closed_store_trait;
