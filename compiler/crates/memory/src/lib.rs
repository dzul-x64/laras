#![no_std]
extern crate alloc;

pub type ObjId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemObj {
    pub id: ObjId,
    pub size: usize,
    pub align: usize,
    pub alive: bool,
    pub mutable: bool,
    pub initialized: bool,
    pub active_mut_borrow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ptr {
    pub prov: ObjId,
    pub offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemError {
    UnknownObject(ObjId),
    StalePointer(ObjId),
    OutOfBounds(ObjId, usize, usize),
    Unaligned(usize, usize),
    ImmutableWrite(ObjId),
    AliasConflict(ObjId),
    UninitializedRead(ObjId),
}

pub fn check_read(objs: &[MemObj], p: Ptr, len: usize, req_align: usize) -> Result<(), MemError> {
    let o = objs
        .iter()
        .find(|o| o.id == p.prov)
        .ok_or(MemError::UnknownObject(p.prov))?;
    if !o.alive {
        return Err(MemError::StalePointer(o.id));
    }
    if req_align == 0 || p.offset % req_align != 0 {
        return Err(MemError::Unaligned(p.offset, req_align));
    }
    let end = p
        .offset
        .checked_add(len)
        .ok_or(MemError::OutOfBounds(o.id, p.offset, o.size))?;
    if end > o.size {
        return Err(MemError::OutOfBounds(o.id, p.offset, o.size));
    }
    if !o.initialized {
        return Err(MemError::UninitializedRead(o.id));
    }
    if o.active_mut_borrow {
        return Err(MemError::AliasConflict(o.id));
    }
    Ok(())
}

pub fn check_write(objs: &[MemObj], p: Ptr, len: usize, req_align: usize) -> Result<(), MemError> {
    let o = objs
        .iter()
        .find(|o| o.id == p.prov)
        .ok_or(MemError::UnknownObject(p.prov))?;
    if !o.alive {
        return Err(MemError::StalePointer(o.id));
    }
    if !o.mutable {
        return Err(MemError::ImmutableWrite(o.id));
    }
    if req_align == 0 || p.offset % req_align != 0 {
        return Err(MemError::Unaligned(p.offset, req_align));
    }
    let end = p
        .offset
        .checked_add(len)
        .ok_or(MemError::OutOfBounds(o.id, p.offset, o.size))?;
    if end > o.size {
        return Err(MemError::OutOfBounds(o.id, p.offset, o.size));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_model_guards() {
        let objs = [
            MemObj { id: 1, size: 16, align: 8, alive: true, mutable: true, initialized: true, active_mut_borrow: false },
            MemObj { id: 2, size: 16, align: 8, alive: false, mutable: true, initialized: true, active_mut_borrow: false },
            MemObj { id: 3, size: 16, align: 8, alive: true, mutable: false, initialized: true, active_mut_borrow: false },
            MemObj { id: 4, size: 16, align: 8, alive: true, mutable: true, initialized: false, active_mut_borrow: false },
            MemObj { id: 5, size: 16, align: 8, alive: true, mutable: true, initialized: true, active_mut_borrow: true },
        ];
        assert_eq!(check_read(&objs, Ptr { prov: 1, offset: 8 }, 8, 8), Ok(()));
        assert_eq!(check_write(&objs, Ptr { prov: 1, offset: 0 }, 8, 8), Ok(()));
        assert_eq!(check_read(&objs, Ptr { prov: 2, offset: 0 }, 4, 4), Err(MemError::StalePointer(2)));
        assert_eq!(check_read(&objs, Ptr { prov: 1, offset: 12 }, 8, 4), Err(MemError::OutOfBounds(1, 12, 16)));
        assert_eq!(check_read(&objs, Ptr { prov: 1, offset: 2 }, 4, 4), Err(MemError::Unaligned(2, 4)));
        assert_eq!(check_write(&objs, Ptr { prov: 3, offset: 0 }, 4, 4), Err(MemError::ImmutableWrite(3)));
        assert_eq!(check_read(&objs, Ptr { prov: 4, offset: 0 }, 4, 4), Err(MemError::UninitializedRead(4)));
        assert_eq!(check_read(&objs, Ptr { prov: 5, offset: 0 }, 4, 4), Err(MemError::AliasConflict(5)));
    }
}
