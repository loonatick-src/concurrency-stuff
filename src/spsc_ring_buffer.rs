use std::cell::UnsafeCell;
use std::sync::atomic::AtomicUsize;
use std::mem::MaybeUninit;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

use crate::cache_line_aligned::CacheLineAligned;

pub struct Sender<'a, T, const N: usize> {
    buf: &'a SPSCRingBuffer<T, N>,
    read_idx_cache: usize,
}

impl<'a, T, const N: usize> Sender<'a, T, N> {
    pub fn new(spsc: &'a SPSCRingBuffer<T, N>) -> Self {
        Self {
            buf: spsc,
            read_idx_cache: 0,
        }
    }
    
    pub fn try_send(&mut self, value: T) -> bool {
        self.buf.try_push(value, &mut self.read_idx_cache)
    }

    pub fn send(&mut self, value: T) {
        self.buf.push(value, &mut self.read_idx_cache)
    }
}

unsafe impl<'a, T, const N: usize> Send for Sender<'a, T, N> {}

pub struct Receiver<'a, T, const N: usize> {
    buf: &'a SPSCRingBuffer<T, N>,
    write_idx_cache: usize,
}

impl<'a, T, const N:usize> Receiver<'a, T, N> {
    pub fn new(spsc: &'a SPSCRingBuffer<T, N>) -> Self {
        Self {
            buf: spsc,
            write_idx_cache: 0,
        }
    }
        
    pub fn receive(&mut self) -> T {
        todo!()
    }

    pub fn try_receive(&mut self) -> Option<T> {
        let opt_value = self.buf.front(&mut self.write_idx_cache);
        if opt_value.is_some() {
            self.buf.pop();
        }
        opt_value
    }
}

unsafe impl<'a, T, const N: usize> Send for Receiver<'a, T, N> {}

pub struct SPSCRingBuffer<T, const N: usize> {
    buffer: CacheLineAligned<Box<[UnsafeCell<MaybeUninit<T>>; N]>>,
    read_idx: CacheLineAligned<AtomicUsize>,
    write_idx: CacheLineAligned<AtomicUsize>,
}

// hopefully I do not need to implement `Sync` for this type.

impl<T, const N: usize> SPSCRingBuffer<T, N> {
    pub fn new() -> Self {
        Self {
            buffer: Box::new([const { UnsafeCell::new(MaybeUninit::uninit()) }; N]).into(),
            read_idx: AtomicUsize::new(0).into(),
            write_idx: AtomicUsize::new(0).into(),
        }
    }
    
    fn slot(&self, i: usize) -> *mut MaybeUninit<T> {
        // SAFETY: i is already reduced mod N by the caller, or reduce here
        unsafe { self.buffer.get_unchecked(i % N).get() }
    }


    pub fn split<'a>(&'a self) -> (Sender<'a, T, N>, Receiver<'a, T, N>) {
        (Sender::new(self), Receiver::new(self))
    }

    // non-blocking
    fn try_push(&self, value: T, read_idx_cache: &mut usize) -> bool {
        let write_idx = self.write_idx.load(Relaxed);
        let mut next_write_idx = write_idx.wrapping_add(1);
        if next_write_idx == N {
            next_write_idx = 0;
        }

        // TODO: remember to update read_idx_cacehed.
        if next_write_idx == *read_idx_cache {
            *read_idx_cache = self.read_idx.load(Acquire);
            if next_write_idx == *read_idx_cache {
                return false;
            }
        }
        unsafe { (*self.slot(write_idx)).write(value); }
        self.write_idx.store(next_write_idx, Release);
        true
    }

    // blocking push
    pub fn push(&self, value: T, read_idx_cache: &mut usize) {
        todo!()
    }

    pub fn front(&self, write_idx_cache: &mut usize) -> Option<T> {
        let read_idx = self.read_idx.load(Relaxed);
        if read_idx == *write_idx_cache {
            *write_idx_cache = self.write_idx.load(Acquire);
            if *write_idx_cache == read_idx {
                return None;
            }
        }
        let value = unsafe { (*self.slot(read_idx)).assume_init_read() };
        Some(value)
    }

    pub fn pop(&self) {
        let read_idx = self.read_idx.load(Relaxed);
        if self.write_idx.load(Acquire) == read_idx {
            panic!("Call `front` before calling this `pop`!");
        }
        // TODO: bobby
        let mut next_read_idx = read_idx.wrapping_add(1);
        if next_read_idx == N {
            next_read_idx = 0;
        }
        self.read_idx.store(next_read_idx, Release);
    }

    fn send(&self, value: T, read_idx_cache: &mut usize) {
        todo!()
    }
}

#[cfg(test)]
mod spsc_ring_buffer_tests {
    use super::*;
    use std::thread;

    #[test]
    fn test1() {
        let n_values = 1000;
        let rb = SPSCRingBuffer::<i32, 32>::new();
        let (mut sender, mut receiver) = rb.split();
        let mut values: Vec<i32> = vec![];
        thread::scope(|s| {
            s.spawn(move || {
                for i in 0..n_values {
                    while !sender.try_send(i) {
                    }
                }
            });
            
            for _ in 0..n_values {
                loop {
                    if let Some(value) = receiver.try_receive() {
                        values.push(value);
                        break;
                    }
                }
            }
        });
        let values = values;
        assert_eq!(values.len(), n_values as usize);
        assert_eq!(values, (0..n_values).collect::<Vec<i32>>());
    }
}
