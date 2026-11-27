use std::{borrow::Cow, cell::Cell, ops::RangeBounds, range::Range};

use crate::{
    ArgErrCtx, ArgErrKind, ArgError, ArgInto, FromArg, FromArgs, FromRead,
    Result, arg_list, arg_to_string_lossy, bool_arg, key_arg, key_mval_arg,
    key_val_arg, mval_arg, opt_bool_arg, split_arg, suffix_arg, try_set_arg,
    try_set_arg_with, utils::get_range, val_arg,
};

/// Helper for parsing arguments.
///
/// Reference to pareg structure. Mutating this can mutate original
/// [`crate::Pareg`] structure. You can use [`ParegRef::mutates_original`] to
/// check if this instance will mutate original pareg.
///
/// Note that the clones will not affect the original pareg even if the
/// original [`ParegRef`] did so you can clone if you don't want to mutate the
/// original.
///
/// In contrast to [`crate::Pareg`], it allows
/// calling mutable functions while there are immutable references to the
/// original arguments.
#[derive(Debug)]
pub struct ParegRef<'a, S: ArgInto<'a> = String> {
    args: &'a [S],
    cur: Cow<'a, Cell<usize>>,
}

impl<'a, S: ArgInto<'a>> ParegRef<'a, S> {
    /// Creates referenced pareg from arguments and current index.
    #[inline]
    pub fn new(args: &'a [S], cur: impl Into<Cow<'a, Cell<usize>>>) -> Self {
        Self {
            args,
            cur: cur.into(),
        }
    }

    /// Creates detached pareg reference from arguments and current index.
    #[inline]
    pub fn new_detached(args: &'a [S], pos: usize) -> Self {
        Self::new(args, Cow::Owned(Cell::new(pos)))
    }

    /// Create new atached pareg reference from arguments and current index.
    #[inline]
    pub fn new_atached(args: &'a [S], pos: &'a Cell<usize>) -> Self {
        Self::new(args, Cow::Borrowed(pos))
    }

    /// Checks if this instance will mutate original [`crate::Pareg`]. If you
    /// don't want to mutate the orignal, you can create clone or call
    /// [`ParegRef::detach`].
    #[inline]
    pub fn mutates_original(&self) -> bool {
        matches!(self.cur, Cow::Borrowed(_))
    }

    /// Detach from the original pareg structure. Mutating this will no longer
    /// mutate the original [`crate::Pareg`] structure (if it did before).
    pub fn detach(&mut self) {
        self.cur = Cow::Owned(self.cur.as_ref().clone());
    }

    /// Get the next string in the arguments.
    ///
    /// Note that this may return empty string if the underlaying conversion to
    /// string fails (e.g. when converting from OsString with invalid unicode)
    pub fn next_str(&mut self) -> Option<&'a str> {
        self.next().map(|a| a.arg_into().unwrap_or_default())
    }

    /// Get the last returned argument.
    #[inline]
    pub fn cur(&self) -> Option<&'a S> {
        let idx = self.cur.get();
        (idx != 0).then(|| &self.args[idx - 1])
    }

    /// Get argument at the given index.
    #[inline]
    pub fn get(&self, idx: usize) -> Option<&'a S> {
        (idx < self.args.len()).then(|| &self.args[idx])
    }

    /// Get value that will be returned with the next call to `next`.
    #[inline]
    pub fn peek(&self) -> Option<&'a S> {
        self.get(self.cur.get())
    }

    /// Gets the remaining arguments (not including the current).
    #[inline]
    pub fn remaining(&self) -> &'a [S] {
        &self.args[self.cur.get()..]
    }

    /// Gets the remaining arguments (including the current).
    #[inline]
    pub fn cur_remaining(&self) -> &'a [S] {
        &self.args[self.cur.get().saturating_sub(1)..]
    }

    /// Gets all the arguments (including the first one).
    #[inline]
    pub fn all_args(&self) -> &'a [S] {
        self.args
    }

    /// Jump so that the argument at index `idx` is the next argument. Gets the
    /// argument at `idx - 1`.
    #[inline]
    pub fn jump(&mut self, idx: usize) -> Option<&'a S> {
        self.cur.set(idx.min(self.args.len()));
        self.cur()
    }

    /// Equivalent to calling next `cnt` times.
    #[inline]
    pub fn skip_args(&mut self, cnt: usize) -> Option<&'a S> {
        self.jump(self.cur.get() + cnt)
    }

    /// Skip all remaining arguments and return the last.
    #[inline]
    pub fn skip_all(&mut self) -> Option<&'a S> {
        self.jump(self.args.len())
    }

    /// Jump to the zeroth argument.
    #[inline]
    pub fn reset(&mut self) {
        self.jump(0);
    }

    /// Undo reading the last argument. Does nothing if there is no argument to
    /// undo.
    pub fn undo1(&mut self) {
        self.cur.set(self.cur.get().saturating_sub(1));
    }

    /// Get the index of the next argument.
    #[inline]
    pub fn next_idx(&self) -> Option<usize> {
        let cur = self.cur.get();
        (cur < self.args.len()).then_some(cur)
    }

    /// Get index of the current argument.
    #[inline]
    pub fn cur_idx(&self) -> Option<usize> {
        let cur = self.cur.get();
        (cur != 0 && (cur - 1) < self.args.len()).then(|| cur - 1)
    }

    /// Perform manual parsing on the next argument. This is will make the
    /// errors have better messages than just doing the parsing without
    /// [`ParegRef`].
    ///
    /// `pareg.next_manual(foo)` is equivalent to
    /// `pareg.map_err(foo(pareg.next()))`.
    #[inline]
    pub fn next_manual<T>(
        &mut self,
        f: impl FnOnce(&'a str) -> Result<T>,
    ) -> Result<T> {
        let a = self.next_arg()?;
        self.map_res(f(a))
    }

    /// Perform manual parsing on the next argument. This is will make the
    /// errors have better messages than just doing the parsing without
    /// [`ParegRef`].
    ///
    /// `pareg.cur_manual(foo)` is equivalent to
    /// `pareg.map_err(foo(pareg.cur()))`.
    pub fn cur_manual<T>(
        &self,
        f: impl FnOnce(&'a str) -> Result<T>,
    ) -> Result<T> {
        self.map_res(f(self.cur_arg()?))
    }

    /// Parses the next value in the iterator.
    #[inline]
    pub fn next_arg<T: FromArg<'a>>(&mut self) -> Result<T> {
        if let Some(a) = self.next() {
            self.map_res(a.arg_into())
        } else {
            Err(self.err_no_more_arguments())
        }
    }

    /// Uses the function [`key_mval_arg`] on the next argument.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and `value` that is
    /// also parsed to the given type.
    ///
    /// In case that there is no `'='`, value is `None`.
    #[inline]
    pub fn next_key_mval<K: FromArg<'a>, V: FromArg<'a>>(
        &mut self,
        sep: char,
    ) -> Result<(K, Option<V>)> {
        let arg = self.next_arg()?;
        self.map_res(key_mval_arg(arg, sep))
    }

    /// Uses the function [`key_val_arg`] on the next value.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and `value` that is
    /// also parsed to the given type.
    ///
    /// In case that there is no `'='`, returns [`ArgErrKind::NoValue`].
    #[inline]
    pub fn next_key_val<K: FromArg<'a>, V: FromArg<'a>>(
        &mut self,
        sep: char,
    ) -> Result<(K, V)> {
        let arg = self.next_arg()?;
        self.map_res(key_val_arg(arg, sep))
    }

    /// Uses the function [`bool_arg`] on the next value.
    ///
    /// Parse bool value in a specific way. If the value of lowercase `arg` is
    /// equal to `t` returns true, if it is equal to `f` returns false and
    /// otherwise returns error.
    #[inline]
    pub fn next_bool(&mut self, t: &str, f: &str) -> Result<bool> {
        let arg = self.next_arg()?;
        self.map_res(bool_arg(t, f, arg))
    }

    /// Uses the function [`opt_bool_arg`] on the next argument.
    ///
    /// Parse bool value in a specific way. If the value of lowercase `arg` is
    /// equal to `t` returns true, if it is equal to `f` returns false and
    /// if it is equal to `n` returns [`None`]. Otherwise returns error.
    #[inline]
    pub fn next_opt_bool(
        &mut self,
        t: &str,
        f: &str,
        n: &str,
    ) -> Result<Option<bool>> {
        let arg = self.next_arg()?;
        self.map_res(opt_bool_arg(t, f, n, arg))
    }

    /// Uses the function [`key_arg`] on the next value.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and discards `value`.
    ///
    /// In case that there is no `'='`, parses the whole input.
    #[inline]
    pub fn next_key<T: FromArg<'a>>(&mut self, sep: char) -> Result<T> {
        let arg = self.next_arg()?;
        self.map_res(key_arg(arg, sep))
    }

    /// Uses the function [`val_arg`] on the next value.
    ///
    /// If sep was `'='`, parses `"key=value"` into `value` that is parsed to the
    /// given type.
    ///
    /// In case that there is no `'='`, returns [`ArgErrKind::NoValue`].
    #[inline]
    pub fn next_val<T: FromArg<'a>>(&mut self, sep: char) -> Result<T> {
        let arg = self.next_arg()?;
        self.map_res(val_arg(arg, sep))
    }

    /// Uses the function [`mval_arg`] on the next argument.
    ///
    /// If sep was `'='`, parses `"key=value"` into `value` that is parsed to the
    /// given type.
    ///
    /// In case that there is no `'='`, value is `None`.
    #[inline]
    pub fn next_mval<T: FromArg<'a>>(
        &mut self,
        sep: char,
    ) -> Result<Option<T>> {
        let arg = self.next_arg()?;
        self.map_res(mval_arg(arg, sep))
    }

    /// Parses the last returned value from the iterator.
    #[inline]
    pub fn cur_arg<T: FromArg<'a>>(&self) -> Result<T> {
        if let Some(arg) = self.cur() {
            self.map_res(arg.arg_into())
        } else {
            panic!("No last argument to parse.");
        }
    }

    /// Uses the function [`key_mval_arg`] on the last argument. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and `value` that is
    /// also parsed to the given type.
    ///
    /// In case that there is no `'='`, value is `None`.
    #[inline]
    pub fn cur_key_mval<K: FromArg<'a>, V: FromArg<'a>>(
        &self,
        sep: char,
    ) -> Result<(K, Option<V>)> {
        self.map_res(key_mval_arg(self.cur_arg()?, sep))
    }

    /// Uses the function [`key_val_arg`] on the next value. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and `value` that is
    /// also parsed to the given type.
    ///
    /// In case that there is no `'='`, returns [`ArgErrKind::NoValue`].
    #[inline]
    pub fn cur_key_val<K: FromArg<'a>, V: FromArg<'a>>(
        &self,
        sep: char,
    ) -> Result<(K, V)> {
        self.map_res(key_val_arg(self.cur_arg()?, sep))
    }

    /// Uses the function [`bool_arg`] on the next value. If there is no last
    /// argument, returns `ArgError::NoLastArgument`.
    ///
    /// Parse bool value in a specific way. If the value of lowercase `arg` is
    /// equal to `t` returns true, if it is equal to `f` returns false and
    /// otherwise returns error.
    #[inline]
    pub fn cur_bool(&self, t: &str, f: &str) -> Result<bool> {
        self.map_res(bool_arg(t, f, self.cur_arg()?))
    }

    /// Uses the function [`opt_bool_arg`] on the next argument. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// Parse bool value in a specific way. If the value of lowercase `arg` is
    /// equal to `t` returns true, if it is equal to `f` returns false and
    /// if it is equal to `n` returns [`None`]. Otherwise returns error.
    #[inline]
    pub fn cur_opt_bool(
        &self,
        t: &str,
        f: &str,
        n: &str,
    ) -> Result<Option<bool>> {
        self.map_res(opt_bool_arg(t, f, n, self.cur_arg()?))
    }

    /// Uses the function [`key_arg`] on the next argument. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// If sep was `'='`, parses `"key=value"` into `"key"` and discards `value`.
    ///
    /// In case that there is no `'='`, parses the whole input.
    #[inline]
    pub fn cur_key<T: FromArg<'a>>(&self, sep: char) -> Result<T> {
        self.map_res(key_arg(self.cur_arg()?, sep))
    }

    /// Uses the function [`val_arg`] on the next argument. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// If sep was `'='`, parses `"key=value"` into `value` that is parsed to the
    /// given type.
    ///
    /// In case that there is no `'='`, returns [`ArgErrKind::NoValue`].
    #[inline]
    pub fn cur_val<T: FromArg<'a>>(&self, sep: char) -> Result<T> {
        self.map_res(val_arg(self.cur_arg()?, sep))
    }

    /// Uses the function [`mval_arg`] on the next argument. If there is no
    /// last argument, returns `ArgError::NoLastArgument`.
    ///
    /// If sep was `'='`, parses `"key=value"` into `value` that is parsed to the
    /// given type.
    ///
    /// In case that there is no `'='`, value is `None`.
    #[inline]
    pub fn cur_mval<T: FromArg<'a>>(&self, sep: char) -> Result<Option<T>> {
        self.map_res(mval_arg(self.cur_arg()?, sep))
    }

    /// Split the current argument by the given separator and return the parsed
    /// value after the separator or if there is no such separator, parse the
    /// next argument.
    #[inline]
    pub fn cur_val_or_next<T: FromArg<'a>>(&mut self, sep: char) -> Result<T> {
        if let Some(res) = self.cur_mval(sep)? {
            Ok(res)
        } else {
            self.next_arg()
        }
    }

    /// Tries to set the value of `res` to some if it is none. Throws error if it
    /// is some.
    #[inline]
    pub fn try_set_cur_with<T>(
        &self,
        res: &mut Option<T>,
        f: impl FnOnce(&'a str) -> Result<T>,
    ) -> Result<()> {
        self.map_res(try_set_arg_with(res, self.cur_arg()?, f))
    }

    /// Tries to set the value of `res` to some if it is none. Throws error if it
    /// is some.
    #[inline]
    pub fn try_set_next_with<T>(
        &mut self,
        res: &mut Option<T>,
        f: impl FnOnce(&'a str) -> Result<T>,
    ) -> Result<()> {
        let arg = self.next_arg()?;
        self.map_res(try_set_arg_with(res, arg, f))
    }

    /// Tries to set the value of `res` to some if it is none. Throws error if it
    /// is some.
    #[inline]
    pub fn try_set_cur<T: FromArg<'a>>(
        &self,
        res: &mut Option<T>,
    ) -> Result<()> {
        self.map_res(try_set_arg(res, self.cur_arg()?))
    }

    /// Tries to set the value of `res` to some if it is none. Throws error if it
    /// is some.
    #[inline]
    pub fn try_set_next<T: FromArg<'a>>(
        &mut self,
        res: &mut Option<T>,
    ) -> Result<()> {
        let arg = self.next_arg()?;
        self.map_res(try_set_arg(res, arg))
    }

    /// Splits last argument by separator `sep` and parses each word into a
    /// resulting vector.
    ///
    /// Difference from [`ParegRef::cur_list`] is that this will first to split
    /// and than try to parse.
    #[inline]
    pub fn split_cur<T: FromArg<'a>>(&self, sep: &str) -> Result<Vec<T>> {
        self.map_res(split_arg(self.cur_arg()?, sep))
    }

    /// Parses multiple values in last argument separated by `sep`.
    ///
    /// Unlike [`ParegRef::split_cur`], this will first try to parse and than
    /// check if the separator is present. So valid values may contain contents
    /// of `sep`, and it will properly parse the vales, whereas
    /// [`ParegRef::split_cur`] would split `arg` and than try to parse.
    #[inline]
    pub fn cur_list<T: FromRead>(&self, sep: &str) -> Result<Vec<T>> {
        self.map_res(arg_list(self.cur_arg()?, sep))
    }

    /// Splits next argument by separator `sep` and parses each word into a
    /// resulting vector.
    ///
    /// Difference from [`ParegRef::next_list`] is that this will first to
    /// split and than try to parse.
    pub fn split_next<T: FromArg<'a>>(&mut self, sep: &str) -> Result<Vec<T>> {
        let arg = self.next_arg()?;
        self.map_res(split_arg(arg, sep))
    }

    /// Parses multiple values in next argument separated by `sep`.
    ///
    /// Unlike [`ParegRef::split_next`], this will first try to parse and than
    /// check if the separator is present. So valid values may contain contents
    /// of `sep`, and it will properly parse the vales, whereas
    /// [`ParegRef::split_next`] would split `arg` and than try to parse.
    pub fn next_list<T: FromRead>(&mut self, sep: &str) -> Result<Vec<T>> {
        let arg = self.next_arg()?;
        self.map_res(arg_list(arg, sep))
    }

    /// Leave parsing of the next arguments to the `FromArgs` implementation of
    /// `T`.
    pub fn next_sub<T: FromArgs<'a>>(&mut self) -> Result<T> {
        T::parse_args(self)
    }

    /// Leave the parsing of the current and following arguments to the
    /// `FromArgs` implementation of `T`.
    pub fn cur_sub<T: FromArgs<'a>>(&mut self) -> Result<T> {
        T::parse_args(self.cur_sub_manual())
    }

    /// Get reference to ParegRef to parse sub arguments from next argument.
    pub fn next_sub_manual(&mut self) -> &mut Self {
        self
    }

    /// Get reference to ParegRef to parse sub arguments from current argument.
    pub fn cur_sub_manual(&mut self) -> &mut Self {
        self.undo1();
        self
    }

    /// Check that the next argument has the given prefix and parse the
    /// suffix.
    pub fn next_suffix<T: FromArg<'a>>(&mut self, prefix: &str) -> Result<T> {
        let arg = self.next_arg()?;
        self.map_res(suffix_arg(prefix, arg))
    }

    /// Check that the current argument has the given prefix and parse the
    /// suffix.
    pub fn cur_suffix<T: FromArg<'a>>(&mut self, prefix: &str) -> Result<T> {
        let arg = self.cur_arg()?;
        self.map_res(suffix_arg(prefix, arg))
    }

    /// Creates pretty error that the last argument (cur) is unknown.
    #[inline]
    pub fn err_unknown_argument(&self) -> ArgError {
        let arg = self.cur().map(arg_to_string_lossy).unwrap_or_default();
        let long_message = self
            .cur()
            .is_some()
            .then(|| format!("Unknown argument `{arg}`").into());
        ArgError::new(ArgErrCtx {
            args: self.args.iter().map(arg_to_string_lossy).collect(),
            error_idx: self.cur.get().saturating_sub(1),
            error_span: (0..arg.len()).into(),
            inline_msg: Some("Unknown argument.".into()),
            long_msg: long_message,
            ..ArgErrCtx::new(ArgErrKind::UnknownArgument)
        })
    }

    /// Creates error that says that the current argument has invalid value.
    #[inline]
    pub fn err_invalid(&self) -> ArgError {
        self.err_invalid_span(usize::MAX..usize::MAX)
    }

    /// Creates error that says that the given part of the current argument has
    /// invalid value.
    #[inline]
    pub fn err_invalid_value(&self, value: String) -> ArgError {
        self.map_err(ArgError::invalid_value(
            "Invalid value for argument.",
            value,
        ))
    }

    /// Creates error that sais that the current argument is specified too many
    /// times.
    #[inline]
    pub fn err_cur_too_many_arguments(&self) -> ArgError {
        self.map_err(ArgError::too_many_arguments(
            "Argument specified too many times.",
            arg_to_string_lossy(&self.args[self.cur.get().saturating_sub(1)]),
        ))
    }

    /// Creates error that says that the given part of the current argument has
    /// invalid value.
    #[inline]
    pub fn err_invalid_span(&self, span: impl RangeBounds<usize>) -> ArgError {
        let value = self.cur().map(arg_to_string_lossy).unwrap_or_default();
        let mut span = get_range(span);
        if span.start > value.len() || span.end > value.len() {
            span = Range::from(0..value.len());
        }
        self.map_err(ArgError::invalid_value(
            "Invalid value for argument",
            String::new(),
        ))
        .spanned(span)
    }

    /// Creates pretty error that there should be more arguments but there are
    /// no more arguments.
    pub fn err_no_more_arguments(&self) -> ArgError {
        let last = self.args.last().map(arg_to_string_lossy);
        let pos = last.as_deref().map_or(0, |a| a.len());
        let long_message = last.map(|a| {
            format!("Expected more arguments after the argument `{a}`.",)
                .into()
        });
        ArgError::new(ArgErrCtx {
            args: self.args.iter().map(arg_to_string_lossy).collect(),
            error_idx: self.args.len().saturating_sub(1),
            error_span: (pos..pos).into(),
            inline_msg: Some("Expected more arguments.".into()),
            long_msg: long_message,
            ..ArgErrCtx::new(ArgErrKind::NoMoreArguments)
        })
    }

    /// Adds additional information to error so that it has better error
    /// message. Consider using [`ParegRef::cur_manual`] or
    /// [`ParegRef::next_manual`] instead.
    #[inline(always)]
    pub fn map_err(&self, err: ArgError) -> ArgError {
        #[allow(unused_mut)]
        let mut res = err.add_args(
            self.args.iter().map(arg_to_string_lossy).collect(),
            self.cur.get().saturating_sub(1),
        );

        #[cfg(feature = "short-errors")]
        {
            res.0.show_args = false;
        }

        res
    }

    /// Adds additional information to error in result so that it has better
    /// error message. Consider using [`ParegRef::cur_manual`] or
    /// [`ParegRef::next_manual`] instead.
    #[inline(always)]
    pub fn map_res<T>(&self, res: Result<T>) -> Result<T> {
        res.map_err(|e| self.map_err(e))
    }
}

impl<'a, T: ArgInto<'a>> Iterator for ParegRef<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let cur = self.cur.get();
        (cur < self.args.len()).then(|| {
            self.cur.set(cur + 1);
            &self.args[cur]
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.remaining().len();
        (len, Some(len))
    }

    fn count(self) -> usize {
        self.remaining().len()
    }

    fn last(self) -> Option<Self::Item> {
        self.remaining().last()
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        let cur = self.cur.get();
        let new = cur + n;
        (new < self.args.len()).then(|| {
            self.cur.set(new);
            &self.args[new]
        })
    }
}

impl<'a, T: ArgInto<'a>> Clone for ParegRef<'a, T> {
    /// Note that the clones will not affect the original pareg even if the
    /// original [`ParegRef`] did.
    fn clone(&self) -> Self {
        Self::new(self.args, Cow::Owned(self.cur.as_ref().clone()))
    }
}
