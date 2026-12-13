use core::cell::UnsafeCell;
use core::marker::PhantomData;

use crate::abi;

use crate::{Serializable, WireFormat};

pub struct Queue<T: Serializable, const N: usize, W: WireFormat> {
    index: i32,
    buffer: UnsafeCell<[u8; N]>,
    wire: W,
    data: PhantomData<T>,
}

/// The input serial port at `index`, carrying values of type `T`.
///
/// ```ignore
/// let inbox = serial_in!(u32, 0);
/// let request = inbox.recv_block();
/// ```
///
/// The buffer is sized from `T`, so the wire width is never yours to write down.
/// This is how to build one: [`Queue::new`] takes that width as a second
/// parameter and has nothing to infer it from.
///
/// Values are read as the dictionary's `Wire` serializes them. The macro finds it through the
/// sequence crate's `use <crate>::*;`, so a module without that import gets ``cannot find
/// value `__fprime_serial_needs_the_sequence_crate_glob_import` ``.
#[macro_export]
macro_rules! serial_in {
    ($t:ty, $index:expr) => {
        $crate::Queue::<$t, { <$t as $crate::Serializable>::SIZE }, _>::new(
            $index,
            __fprime_serial_needs_the_sequence_crate_glob_import,
        )
    };
}

impl<T: Serializable, const N: usize, W: WireFormat> Queue<T, N, W> {
    pub fn new(index: i32, wire: W) -> Queue<T, N, W> {
        const { assert!(N == T::SIZE) };

        Queue {
            index,
            buffer: UnsafeCell::new([0; N]),
            wire,
            data: Default::default(),
        }
    }

    /// The first `written` bytes of the buffer, as the host just filled them.
    fn received(&self, written: u32) -> &[u8] {
        // SAFETY: the host writes the buffer only during a `serial_recv`, and the one that
        // filled it has returned. A guest is single-threaded, and both callers deserialize
        // from this borrow and drop it before they return, so no other receive on this queue
        // can start while it is live.
        let buffer = unsafe { &*self.buffer.get() };
        &buffer[0..(written as usize)]
    }

    pub fn recv_block(&self) -> T {
        let mut written: u32 = 0;

        let _ = unsafe {
            abi::serial_recv(
                self.index,
                self.buffer.get() as u32,
                N as u32,
                (&mut written) as *mut u32 as u32,
                /* blocking */ 0,
            )
        };

        T::deserialize(self.received(written), self.wire)
    }

    pub fn recv_poll(&self) -> Option<T> {
        let mut written: u32 = 0;

        let status = unsafe {
            abi::serial_recv(
                self.index,
                self.buffer.get() as u32,
                N as u32,
                (&mut written) as *mut u32 as u32,
                /* non blocking */ 1,
            )
        };

        if status == 0 {
            Some(T::deserialize(self.received(written), self.wire))
        } else {
            None
        }
    }
}

pub struct Sender<T: Serializable, const N: usize, W: WireFormat> {
    index: i32,
    buffer: UnsafeCell<[u8; N]>,
    wire: W,
    data: PhantomData<T>,
}

/// The output serial port at `index`, carrying values of type `T`.
///
/// ```ignore
/// let outbox = serial_out!(u32, 0);
/// outbox.send(1);
/// ```
///
/// The counterpart of [`serial_in!`], and sized and serialized the same way.
#[macro_export]
macro_rules! serial_out {
    ($t:ty, $index:expr) => {
        $crate::Sender::<$t, { <$t as $crate::Serializable>::SIZE }, _>::new(
            $index,
            __fprime_serial_needs_the_sequence_crate_glob_import,
        )
    };
}

impl<T: Serializable, const N: usize, W: WireFormat> Sender<T, N, W> {
    pub fn new(index: i32, wire: W) -> Sender<T, N, W> {
        const { assert!(N == T::SIZE) };

        Sender {
            index,
            buffer: UnsafeCell::new([0; N]),
            wire,
            data: Default::default(),
        }
    }

    pub fn send(&self, value: T) {
        let mut size = 0;

        // SAFETY: a guest is single-threaded and the borrow does not outlive this call, so
        // nothing else can hold a reference to the buffer while this one is live.
        let buffer = unsafe { &mut *self.buffer.get() };
        value.serialize_to(buffer, &mut size, self.wire);

        unsafe { abi::serial_send(self.index, buffer.as_ptr() as u32, size as u32) };
    }
}
