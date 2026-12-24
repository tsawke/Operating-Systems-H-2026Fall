pub mod mapping;

use core::ops::Range;
use crate::error::{Errno, Error, Result};

use alloc::{collections::linked_list::LinkedList, sync::Arc};
pub use mapping::VmMapping;
use ostd::{
    mm::{
        CachePolicy, FrameAllocOptions, MAX_USERSPACE_VADDR, PAGE_SIZE, PageFlags, PageProperty, Segment,
        VmSpace, io_util::HasVmReaderWriter,
    },
    sync::SpinLock,
    task::disable_preempt,
};

pub struct MemorySpace {
    vm_space: Arc<VmSpace>,
    mappings: SpinLock<LinkedList<VmMapping>>,
}

impl MemorySpace {
    pub fn new() -> Self {
        Self {
            vm_space: Arc::new(VmSpace::new()),
            mappings: SpinLock::new(LinkedList::new()),
        }
    }

    pub fn map(&self, mut mapping: VmMapping) -> Segment<()> {
        let guard = disable_preempt();
        let mut cursor_mut = self
            .vm_space
            .cursor_mut(
                &guard,
                &(mapping.base_vaddr()..(mapping.base_vaddr() + mapping.pages() * PAGE_SIZE)),
            )
            .unwrap();
        let frames = FrameAllocOptions::new()
            .alloc_segment(mapping.pages())
            .unwrap();
        for frame in frames.clone() {
            cursor_mut.map(
                frame.into(),
                PageProperty::new_user(mapping.perms(), CachePolicy::Writeback),
            );
        }
        mapping.set_frames(frames.clone());
        self.mappings.lock().push_back(mapping);
        frames
    }

    /// Duplicate self with new phyiscal frames. Also, this will copy the data inside each frame.
    pub fn duplicate(&self) -> Self {
        let new_memory_space = MemorySpace::new();
        let mut new_mappings = new_memory_space.mappings.lock();

        let guard = disable_preempt();
        let mappings = self.mappings.lock();
        for mapping in mappings.iter() {
            let new_frames = FrameAllocOptions::new()
                .alloc_segment(mapping.pages())
                .unwrap();

            let frames = mapping.frames();
            let mut cursor_mut = new_memory_space
                .vm_space
                .cursor_mut(
                    &guard,
                    &(mapping.base_vaddr()..(mapping.base_vaddr() + mapping.pages() * PAGE_SIZE)),
                )
                .unwrap();
            new_frames.writer().write(&mut frames.reader());

            for frame in new_frames.clone() {
                cursor_mut.map(
                    frame.into(),
                    PageProperty::new_user(mapping.perms(), CachePolicy::Writeback),
                );
            }
            let mut mapping =
                VmMapping::new(mapping.base_vaddr(), mapping.pages(), mapping.perms());
            mapping.set_frames(new_frames);

            new_mappings.push_back(mapping);
        }
        drop(new_mappings);
        new_memory_space
    }

    /// Lab10 has one thread per process and no user unmap syscall.
    pub fn contains_user_range(&self, addr: usize, len: usize, required: PageFlags) -> bool {
        let Some(end) = addr.checked_add(len) else { return false; };
        if end > MAX_USERSPACE_VADDR || (addr == 0 && len != 0) {
            return false;
        }
        let mappings = self.mappings.lock();
        let mut next = addr;
        while next < end {
            let Some(mapping) = mappings.iter().find(|mapping| {
                let start = mapping.base_vaddr();
                start <= next && next < start + mapping.pages() * PAGE_SIZE
                    && mapping.perms().contains(required)
            }) else { return false; };
            next = mapping.base_vaddr() + mapping.pages() * PAGE_SIZE;
        }
        true
    }

    /// 准备性参数与覆盖检查，尚不改动 PTE。
    /// 本实验支持 PROT_READ=1 和 PROT_READ|PROT_WRITE=3。
    pub fn protection_request(&self, addr: usize, len: usize, prot: usize)
        -> Result<(Range<usize>, PageFlags)>
    {
        let flags = match prot {
            1 => PageFlags::R,
            3 => PageFlags::RW,
            _ => return Err(Error::new(Errno::EINVAL)),
        };
        if addr % PAGE_SIZE != 0 {
            return Err(Error::new(Errno::EINVAL));
        }
        let rounded = len.checked_add(PAGE_SIZE - 1)
            .ok_or(Error::new(Errno::EINVAL))? / PAGE_SIZE * PAGE_SIZE;
        let end = addr.checked_add(rounded).ok_or(Error::new(Errno::EINVAL))?;
        if end > MAX_USERSPACE_VADDR {
            return Err(Error::new(Errno::EINVAL));
        }
        if !self.contains_user_range(addr, rounded, PageFlags::empty()) {
            return Err(Error::new(Errno::ENOMEM));
        }
        Ok((addr..end, flags))
    }

    /// 准备性元数据分段。由答案在真正修改相应 PTE 后调用。
    /// 修改范围外的映射保留权限、原帧和字节数据。
    pub fn record_protection(&self, range: &Range<usize>, flags: PageFlags) {
        let mut mappings = self.mappings.lock();
        let previous = core::mem::take(&mut *mappings);
        for mapping in previous {
            let start = mapping.base_vaddr();
            let end = start + mapping.pages() * PAGE_SIZE;
            let overlap_start = start.max(range.start);
            let overlap_end = end.min(range.end);
            if overlap_start >= overlap_end {
                mappings.push_back(mapping);
                continue;
            }
            if start < overlap_start {
                mappings.push_back(mapping.slice_with_permissions(start, overlap_start, mapping.perms()));
            }
            mappings.push_back(mapping.slice_with_permissions(overlap_start, overlap_end, flags));
            if overlap_end < end {
                mappings.push_back(mapping.slice_with_permissions(overlap_end, end, mapping.perms()));
            }
        }
    }

    /// 公开的框架一致性检查，同时核对页表和映射记录，不改变权限。
    pub fn permissions_match(&self, range: &Range<usize>, flags: PageFlags) -> bool {
        use ostd::mm::vm_space::VmQueriedItem;
        let guard = disable_preempt();
        for addr in (range.start..range.end).step_by(PAGE_SIZE) {
            let Ok(mut cursor) = self.vm_space.cursor(&guard, &(addr..addr + PAGE_SIZE)) else {
                return false;
            };
            let Ok((_, Some(VmQueriedItem::MappedRam { prop, .. }))) = cursor.query() else {
                return false;
            };
            let access = prop.flags & PageFlags::RWX;
            if access != flags || !self.contains_user_range(addr, PAGE_SIZE, flags) {
                return false;
            }
            for permission in [PageFlags::R, PageFlags::W, PageFlags::X] {
                if !flags.contains(permission) && self.contains_user_range(addr, PAGE_SIZE, permission) {
                    return false;
                }
            }
        }
        true
    }

    pub fn vm_space(&self) -> &Arc<VmSpace> {
        &self.vm_space
    }

    pub fn clear(&self) {
        let guard = disable_preempt();
        let mut cursor = self
            .vm_space
            .cursor_mut(&guard, &(0..MAX_USERSPACE_VADDR))
            .unwrap();
        cursor.unmap(MAX_USERSPACE_VADDR);
        self.mappings.lock().clear();
    }
}

impl Default for MemorySpace {
    fn default() -> Self {
        Self::new()
    }
}
