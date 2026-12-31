/// Used to specify the output of `.opt()`. For parsers with kind [Ignore], `()` is returned. For parsers with kind [Keep], `Option<T>` is returned.
pub trait OptionalOutput {
    type Output<T>;

    fn convert<V>(val: V) -> Self::Output<V>;
}

impl OptionalOutput for Keep {
    type Output<T> = T;

    fn convert<V>(val: V) -> Self::Output<V> {
        val
    }
}

impl OptionalOutput for Ignore {
    type Output<T> = ();

    fn convert<V>(_val: V) -> Self::Output<V> {}
}

/// Indicates that the parsed value should be discarded.
pub struct Ignore;
/// Indicates that the parsed value should be retained when chained together with other parsers.
pub struct Keep;

/// Used to define the output of parsers chained together with `.then`.
pub trait OutputMode: 'static {
    /// The output for a given pair of types, given the mode of the next parser.
    type Output<Next: OutputMode, L, R>;
    /// The output mode of the parser created by chaining two others together.
    type NextMode<Next: OutputMode>: OutputMode;
    fn chain<M: OutputMode, L, R>(l: L, r: R) -> Self::Output<M, L, R>;

    /// Output when Keep followed by Self
    type OutputFromKeep<L, R>;
    /// Next kind when Keep followed by Self
    type NextKindFromKeep: OutputMode;
    fn chain_from_keep<L, R>(l: L, r: R) -> Self::OutputFromKeep<L, R>;

    /// Output when Ignore followed by Self
    type OutputFromIgnore<L, R>;
    /// Next kind when Ignore followed by Self
    type NextKindFromIgnore: OutputMode;
    fn chain_from_ignore<L, R>(l: L, r: R) -> Self::OutputFromIgnore<L, R>;
}

impl OutputMode for Keep {
    type Output<Next: OutputMode, L, R> = Next::OutputFromKeep<L, R>;
    type NextMode<Next: OutputMode> = Next::NextKindFromKeep;
    fn chain<M: OutputMode, L, R>(l: L, r: R) -> Self::Output<M, L, R> {
        M::chain_from_keep(l, r)
    }

    type OutputFromKeep<L, R> = (L, R);
    type NextKindFromKeep = Keep;

    fn chain_from_keep<L, R>(l: L, r: R) -> Self::OutputFromKeep<L, R> {
        (l, r)
    }

    type OutputFromIgnore<L, R> = R;
    type NextKindFromIgnore = Keep;

    fn chain_from_ignore<L, R>(_l: L, r: R) -> Self::OutputFromIgnore<L, R> {
        r
    }
}

impl OutputMode for Ignore {
    type Output<Next: OutputMode, L, R> = Next::OutputFromIgnore<L, R>;
    type NextMode<Next: OutputMode> = Next::NextKindFromIgnore;
    fn chain<M: OutputMode, L, R>(l: L, r: R) -> Self::Output<M, L, R> {
        M::chain_from_ignore(l, r)
    }

    type OutputFromKeep<L, R> = L;
    type NextKindFromKeep = Keep;

    fn chain_from_keep<L, R>(l: L, _r: R) -> Self::OutputFromKeep<L, R> {
        l
    }

    type OutputFromIgnore<L, R> = ();
    type NextKindFromIgnore = Ignore;

    fn chain_from_ignore<L, R>(_l: L, _r: R) -> Self::OutputFromIgnore<L, R> {}
}
