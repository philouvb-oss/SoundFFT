use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Tampon circulaire lock-free à producteur et consommateur uniques.
///
/// La capacité doit être une puissance de deux : l'indexation utilise un masque
/// plutôt qu'un modulo. Les compteurs sont incrémentés sans remise à zéro, la
/// différence `write - read` donnant toujours le nombre d'échantillons valides.
pub struct SpscRing {
    buffer: UnsafeCell<Box<[f32]>>,
    capacity: usize,
    mask: usize,
    read: AtomicUsize,
    write: AtomicUsize,
}

// Un seul producteur et un seul consommateur, coordonnés par les atomiques :
// ils n'écrivent et ne lisent jamais le même emplacement simultanément.
unsafe impl Sync for SpscRing {}

impl SpscRing {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 1, "la capacité doit être > 1");
        assert!(
            capacity.is_power_of_two(),
            "la capacité doit être une puissance de deux"
        );
        Self {
            buffer: UnsafeCell::new(vec![0.0; capacity].into_boxed_slice()),
            capacity,
            mask: capacity - 1,
            read: AtomicUsize::new(0),
            write: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Écrit une valeur. Retourne `false` si le tampon est plein.
    pub fn push(&self, value: f32) -> bool {
        let write = self.write.load(Ordering::Relaxed);
        let read = self.read.load(Ordering::Acquire);
        if write.wrapping_sub(read) >= self.capacity() {
            return false;
        }
        // L'emplacement est réservé par `write`, donc aucun autre thread ne le touche.
        unsafe {
            (*self.buffer.get())[write & self.mask] = value;
        }
        self.write.store(write.wrapping_add(1), Ordering::Release);
        true
    }

    /// Lit et consomme une valeur, s'il y en a une.
    #[allow(dead_code)]
    pub fn pop(&self) -> Option<f32> {
        let read = self.read.load(Ordering::Relaxed);
        let write = self.write.load(Ordering::Acquire);
        if read == write {
            return None;
        }
        // L'emplacement est libéré par `read`, donc aucun autre thread ne le touche.
        let value = unsafe { (*self.buffer.get())[read & self.mask] };
        self.read.store(read.wrapping_add(1), Ordering::Release);
        Some(value)
    }

    /// Nombre approximatif d'échantillons disponibles.
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        let write = self.write.load(Ordering::Acquire);
        let read = self.read.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::SpscRing;

    #[test]
    fn fifo_order() {
        let ring = SpscRing::new(4);
        for value in [1.0, 2.0, 3.0] {
            assert!(ring.push(value));
        }
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.pop(), Some(1.0));
        assert_eq!(ring.pop(), Some(2.0));
        assert_eq!(ring.pop(), Some(3.0));
        assert_eq!(ring.pop(), None);
    }

    #[test]
    fn refuses_when_full() {
        let ring = SpscRing::new(2);
        assert!(ring.push(1.0));
        assert!(ring.push(2.0));
        assert!(!ring.push(3.0));
        assert_eq!(ring.len(), 2);
    }

    #[test]
    fn wraps_around() {
        let ring = SpscRing::new(4);
        let cycle = [1.0, 2.0, 3.0, 4.0];
        for _ in 0..6 {
            for &value in &cycle {
                assert!(ring.push(value));
            }
            for &value in &cycle {
                assert_eq!(ring.pop(), Some(value));
            }
        }
        assert!(ring.is_empty());
    }
}
