pub mod area;
pub mod fault;
pub mod mapping;

use alloc::{collections::linked_list::LinkedList, sync::Arc};
use core::ops::Range;
pub use mapping::VmMapping;
use ostd::{
    arch::cpu::context::CpuExceptionInfo,
    mm::{
        CachePolicy, FrameAllocOptions, MAX_USERSPACE_VADDR, PAGE_SIZE, PageFlags, PageProperty,
        Segment, VmSpace, io_util::HasVmReaderWriter, tlb::TlbFlushOp, vm_space::VmQueriedItem,
    },
    sync::Mutex,
    task::disable_preempt,
};
use riscv::register::scause::Exception;

use crate::{
    error::{Errno, Error, Result},
    mm::area::VmArea,
    process::Process,
};

pub fn page_fault_handler(process: &Process, exception: &CpuExceptionInfo) -> Result<()> {
    let mut areas = process.memory_space().areas.lock();
    let area = areas
        .iter_mut()
        .find(|area| area.contains_vaddr(exception.page_fault_addr))
        .ok_or(Error::new(Errno::EFAULT))?;
    area.handle_page_fault(process, exception.page_fault_addr, exception.code)
}

pub struct MemorySpace {
    vm_space: Arc<VmSpace>,
    areas: Mutex<LinkedList<VmArea>>,
}

impl MemorySpace {
    pub fn new() -> Self {
        Self {
            vm_space: Arc::new(VmSpace::new()),
            areas: Mutex::new(LinkedList::new()),
        }
    }

    /// 注册虚拟范围，保留空洞，拒绝与其他已登记区域相交。
    pub fn add_area(&self, area: VmArea) -> Result<()> {
        let mut areas = self.areas.lock();
        let range = area.range();
        if range.start == 0
            || range.start % PAGE_SIZE != 0
            || range.start >= range.end
            || range.end > MAX_USERSPACE_VADDR
        {
            return Err(Error::new(Errno::EINVAL));
        }
        if areas.iter().any(|area| overlaps(&area.range(), &range)) {
            return Err(Error::new(Errno::EEXIST));
        }
        areas.push_back(area);
        Ok(())
    }

    /// 查询与候选范围相交的区域中，最远的区间结尾。结尾不包含在区域内。
    pub fn overlap_end(&self, range: &Range<usize>) -> Option<usize> {
        self.areas
            .lock()
            .iter()
            .map(VmArea::range)
            .filter(|reserved| overlaps(reserved, range))
            .map(|reserved| reserved.end)
            .max()
    }

    pub fn map(&self, mut area: VmArea) -> Segment<()> {
        let mut areas = self.areas.lock();
        let guard = disable_preempt();
        let mut cursor = self.vm_space.cursor_mut(&guard, &area.range()).unwrap();
        let frames = FrameAllocOptions::new()
            .alloc_segment(area.pages())
            .unwrap();
        for (i, frame) in frames.clone().enumerate() {
            cursor.map(
                frame.clone().into(),
                PageProperty::new_user(area.perms(), CachePolicy::Writeback),
            );
            area.add_mapping(VmMapping::new(
                area.base_vaddr() + i * PAGE_SIZE,
                area.perms(),
                frame,
            ));
        }
        areas.push_back(area);
        frames
    }

    /// 同时复制保留区和其中已经建立的私有页。空洞仍由该区的缺页处理器服务。
    pub fn duplicate(&self) -> Self {
        let new = Self::new();
        let mut new_areas = new.areas.lock();
        let areas = self.areas.lock();
        let guard = disable_preempt();
        for area in areas.iter() {
            let mut new_area = VmArea::new_with_handler(
                area.base_vaddr(),
                area.pages(),
                area.perms(),
                area.page_fault_handler().clone(),
            );
            for old in area.mappings() {
                let frame = FrameAllocOptions::new().alloc_frame().unwrap();
                frame.writer().write(&mut old.frame().reader());
                let addr = old.base_vaddr();
                let mut cursor = new
                    .vm_space
                    .cursor_mut(&guard, &(addr..addr + PAGE_SIZE))
                    .unwrap();
                cursor.map(
                    frame.clone().into(),
                    PageProperty::new_user(old.perms(), CachePolicy::Writeback),
                );
                new_area.add_mapping(VmMapping::new(addr, old.perms(), frame));
            }
            new_areas.push_back(new_area);
        }
        drop(guard);
        drop(new_areas);
        new
    }

    /// 内核通过 VmReader/VmWriter 访问用户缓冲区前，以与用户缺页相同的权限补页。
    pub fn ensure_user_range(
        &self,
        process: &Process,
        addr: usize,
        len: usize,
        access: PageFlags,
    ) -> Result<()> {
        if len == 0 {
            return Ok(());
        }
        let end = addr
            .checked_add(len)
            .filter(|end| *end <= MAX_USERSPACE_VADDR)
            .ok_or(Error::new(Errno::EFAULT))?;
        if addr < PAGE_SIZE {
            return Err(Error::new(Errno::EFAULT));
        }
        let mut areas = self.areas.lock();
        for page in (addr / PAGE_SIZE * PAGE_SIZE..end).step_by(PAGE_SIZE) {
            let area = areas
                .iter_mut()
                .find(|area| area.contains_vaddr(page))
                .ok_or(Error::new(Errno::EFAULT))?;
            if let Some(mapping) = area
                .mappings()
                .iter()
                .find(|mapping| mapping.base_vaddr() == page)
            {
                if !mapping.perms().contains(access) {
                    return Err(Error::new(Errno::EFAULT));
                }
            } else {
                let fault = if access == PageFlags::W {
                    Exception::StorePageFault
                } else {
                    Exception::LoadPageFault
                };
                area.handle_page_fault(process, page, fault)
                    .map_err(|_| Error::new(Errno::EFAULT))?;
            }
        }
        Ok(())
    }

    /// 公开观测：扫描调用者页表中的已映射 RAM，不触碰被测用户地址。
    pub fn mapped_pages(&self, addr: usize, len: usize) -> Result<usize> {
        if addr % PAGE_SIZE != 0 || len == 0 || len > 128 * 1024 * 1024 {
            return Err(Error::new(Errno::EINVAL));
        }
        let end = page_end(addr, len)?;
        let guard = disable_preempt();
        let mut cursor = self
            .vm_space
            .cursor(&guard, &(addr..end))
            .map_err(|_| Error::new(Errno::EINVAL))?;
        let mut count = 0;
        while cursor.virt_addr() < end {
            let Some(mapped) = cursor.find_next(end - cursor.virt_addr()) else {
                break;
            };
            cursor.jump(mapped).map_err(|_| Error::new(Errno::EIO))?;
            let (range, item) = cursor.query().map_err(|_| Error::new(Errno::EIO))?;
            if matches!(item, Some(VmQueriedItem::MappedRam { .. })) {
                count += (range.end.min(end) - mapped) / PAGE_SIZE;
            }
            if range.end >= end {
                break;
            }
            cursor.jump(range.end).map_err(|_| Error::new(Errno::EIO))?;
        }
        Ok(count)
    }

    /// 沿用 Lab10 的保护修改，范围须已物化。保留区的未分配页权限不变。
    pub fn protect(&self, addr: usize, len: usize, prot: usize) -> Result<()> {
        let permissions = mmap_permissions(prot)?;
        if addr % PAGE_SIZE != 0 {
            return Err(Error::new(Errno::EINVAL));
        }
        if len == 0 {
            return Ok(());
        }
        let end = page_end(addr, len)?;
        let mut areas = self.areas.lock();
        let guard = disable_preempt();
        let mut cursor = self
            .vm_space
            .cursor_mut(&guard, &(addr..end))
            .map_err(|_| Error::new(Errno::EINVAL))?;
        for page in (addr..end).step_by(PAGE_SIZE) {
            cursor.jump(page).map_err(|_| Error::new(Errno::EIO))?;
            if !matches!(
                cursor.query(),
                Ok((_, Some(VmQueriedItem::MappedRam { .. })))
            ) {
                return Err(Error::new(Errno::ENOMEM));
            }
        }
        cursor.jump(addr).map_err(|_| Error::new(Errno::EIO))?;
        while cursor.virt_addr() < end {
            let start = cursor.virt_addr();
            let changed = cursor
                .protect_next(end - start, |flags, _| {
                    *flags = (*flags & !PageFlags::RWX) | permissions;
                })
                .ok_or(Error::new(Errno::ENOMEM))?;
            cursor
                .flusher()
                .issue_tlb_flush(TlbFlushOp::for_range(changed));
        }
        cursor.flusher().dispatch_tlb_flush();
        cursor.flusher().sync_tlb_flush();
        for area in areas.iter_mut() {
            for mapping in area.mappings_mut() {
                if (addr..end).contains(&mapping.base_vaddr()) {
                    mapping.set_perms(permissions);
                }
            }
        }
        Ok(())
    }

    pub fn vm_space(&self) -> &Arc<VmSpace> {
        &self.vm_space
    }

    pub fn clear(&self) {
        let mut areas = self.areas.lock();
        let guard = disable_preempt();
        let mut cursor = self
            .vm_space
            .cursor_mut(&guard, &(0..MAX_USERSPACE_VADDR))
            .unwrap();
        cursor.unmap(MAX_USERSPACE_VADDR);
        areas.clear();
    }
}

fn overlaps(left: &Range<usize>, right: &Range<usize>) -> bool {
    left.start < right.end && right.start < left.end
}

pub fn page_end(addr: usize, len: usize) -> Result<usize> {
    let rounded = len
        .checked_add(PAGE_SIZE - 1)
        .map(|value| value / PAGE_SIZE * PAGE_SIZE);
    rounded
        .and_then(|value| addr.checked_add(value))
        .filter(|end| *end <= MAX_USERSPACE_VADDR)
        .ok_or(Error::new(Errno::EINVAL))
}

pub fn mmap_permissions(prot: usize) -> Result<PageFlags> {
    let rwx = usize::from(PageFlags::RWX.bits());
    // Sv39 的写页同时需要 R。此实验使用有权限的叶项。
    if prot & !rwx != 0 || prot & 5 == 0 || prot & 3 == 2 {
        return Err(Error::new(Errno::EINVAL));
    }
    Ok(PageFlags::from_bits_truncate(prot as u8))
}

impl Default for MemorySpace {
    fn default() -> Self {
        Self::new()
    }
}
