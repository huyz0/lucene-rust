//! What `equals` compares of a values source: its type and every parameter
//! it was built with, as a list of typed parts.
//!
//! A source's `toString()` is no substitute. Two different sources print
//! alike when it leaves a parameter out (a decoder, a predicate, a missing
//! value), rounds one (`const(1.0)` as a float and as a double), decodes
//! bytes lossily or joins names with a character a name may hold. A boolean
//! query merges its equal clauses, so two such sources would become one.

use std::any::TypeId;
use std::sync::{Arc, Weak};

use crate::function::ValueSource;
use crate::query::Clause;
use crate::values_source::{DoubleValuesSource, LongValuesSource};

/// The parts of one source, appended by its `identity` method. Every source
/// starts with its type ([`Identity::of_type`]), which fixes the parts that
/// follow; a list writes its length first. So two different trees never
/// write the same parts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identity {
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Type(TypeId),
    Num(u64),
    Bytes(Box<[u8]>),
    /// A query a source scores, compared as queries compare.
    Query(Arc<Clause>),
    Shared(Arc<dyn Allocation>),
    /// A source that names no parameters: its address and its type.
    Only(usize, &'static str),
}

/// An `Arc`'s allocation. The `Weak` keeps the address from being given to
/// another value while a key holds it, without keeping the value alive.
trait Allocation: Send + Sync {
    fn addr(&self) -> usize;
    fn bytes(&self) -> usize;
}

struct Held<T: ?Sized> {
    weak: Weak<T>,
    bytes: usize,
}

impl<T: ?Sized + Send + Sync> Allocation for Held<T> {
    fn addr(&self) -> usize {
        self.weak.as_ptr().cast::<()>().addr()
    }
    fn bytes(&self) -> usize {
        self.bytes
    }
}

impl std::fmt::Debug for dyn Allocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#x}", self.addr())
    }
}

impl PartialEq for dyn Allocation {
    fn eq(&self, o: &Self) -> bool {
        self.addr() == o.addr()
    }
}

impl Identity {
    /// `source`'s.
    pub fn of_values(source: &dyn DoubleValuesSource) -> Self {
        let mut id = Self::default();
        source.identity(&mut id);
        id
    }

    /// `source`'s.
    pub fn of_longs(source: &dyn LongValuesSource) -> Self {
        let mut id = Self::default();
        source.identity(&mut id);
        id
    }

    /// `source`'s.
    pub fn of_function(source: &dyn ValueSource) -> Self {
        let mut id = Self::default();
        source.identity(&mut id);
        id
    }

    /// The source's type, first of all its parts.
    pub fn of_type<T: 'static>(&mut self) -> &mut Self {
        self.parts.push(Part::Type(TypeId::of::<T>()));
        self
    }

    /// A source equal to no other: what one whose parameters cannot be
    /// compared is.
    pub fn only<T: ?Sized>(&mut self, source: &T) -> &mut Self {
        self.parts.push(Part::Only(
            std::ptr::from_ref(source).cast::<()>().addr(),
            std::any::type_name::<T>(),
        ));
        self
    }

    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.parts.push(Part::Bytes(v.into()));
        self
    }

    pub fn text(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }

    pub fn num(&mut self, v: u64) -> &mut Self {
        self.parts.push(Part::Num(v));
        self
    }

    pub fn long(&mut self, v: i64) -> &mut Self {
        self.num(v.cast_unsigned())
    }

    pub fn float(&mut self, v: f32) -> &mut Self {
        self.num(u64::from(v.to_bits()))
    }

    pub fn double(&mut self, v: f64) -> &mut Self {
        self.num(v.to_bits())
    }

    /// A float vector, its length included.
    pub fn floats(&mut self, v: &[f32]) -> &mut Self {
        self.bytes(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())
    }

    /// Whether an optional parameter is given, then `write`'s parts of it.
    pub fn option<T>(&mut self, v: Option<T>, write: impl FnOnce(&mut Self, T)) -> &mut Self {
        self.num(u64::from(v.is_some()));
        if let Some(v) = v {
            write(self, v);
        }
        self
    }

    pub fn query(&mut self, q: &Arc<Clause>) -> &mut Self {
        self.parts.push(Part::Query(Arc::clone(q)));
        self
    }

    /// A function or object that only equals itself, as a Java lambda does.
    pub fn shared<T: ?Sized + Send + Sync + 'static>(&mut self, v: &Arc<T>) -> &mut Self {
        self.parts.push(Part::Shared(Arc::new(Held {
            bytes: size_of_val(v.as_ref()),
            weak: Arc::downgrade(v),
        })));
        self
    }

    pub fn values(&mut self, s: &dyn DoubleValuesSource) -> &mut Self {
        s.identity(self);
        self
    }

    pub fn longs(&mut self, s: &dyn LongValuesSource) -> &mut Self {
        s.identity(self);
        self
    }

    pub fn function(&mut self, s: &dyn ValueSource) -> &mut Self {
        s.identity(self);
        self
    }

    pub fn functions(&mut self, all: &[Arc<dyn ValueSource>]) -> &mut Self {
        self.num(all.len() as u64);
        for s in all {
            s.identity(self);
        }
        self
    }

    /// Whether the parts may be kept as a cache's key: a source known only
    /// by its address may be gone when another one takes that address.
    pub(crate) fn outlives_source(&self) -> bool {
        !self.parts.iter().any(|p| matches!(p, Part::Only(..)))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Bytes held by the parts, the allocations their keys pin included.
    pub(crate) fn ram_bytes(&self) -> usize {
        self.parts
            .iter()
            .map(|p| match p {
                Part::Bytes(b) => b.len(),
                Part::Query(_) => size_of::<Clause>(),
                Part::Shared(a) => a
                    .bytes()
                    .saturating_add(size_of::<Held<dyn Fn()>>() + 4 * size_of::<usize>()),
                Part::Type(_) | Part::Num(_) | Part::Only(..) => 0,
            })
            .fold(
                self.parts.capacity().saturating_mul(size_of::<Part>()),
                usize::saturating_add,
            )
    }
}

/// Equal parts hash alike. A query hashes as its kind alone.
impl std::hash::Hash for Identity {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        for p in &self.parts {
            match p {
                Part::Type(t) => t.hash(h),
                Part::Num(n) => n.hash(h),
                Part::Bytes(b) => b.hash(h),
                Part::Query(q) => std::mem::discriminant(q.as_ref()).hash(h),
                Part::Shared(a) => a.addr().hash(h),
                Part::Only(a, name) => (a, name).hash(h),
            }
        }
    }
}

#[cfg(test)]
mod tests;
