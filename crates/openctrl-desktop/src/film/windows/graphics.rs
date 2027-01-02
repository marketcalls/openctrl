//! The part of the graphics card that is needed to get the pictures of Windows into memory.

use super::draw::Surface;
use crate::windows::points::Area;
use windows::Graphics::DirectX::Direct3D11::{IDirect3DDevice, IDirect3DSurface};
use windows::Win32::Foundation::{E_UNEXPECTED, HMODULE};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::core::{Interface, Result};

/// Only one thread has it.
pub struct Card {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    /// The same device, as the pictures of the screen want it.
    pub for_pictures: IDirect3DDevice,
}

impl Card {
    /// Without a graphics card, Windows computes everything itself. That is slower and looks the same.
    pub fn open() -> Result<Card> {
        Card::of(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Card::of(D3D_DRIVER_TYPE_WARP))
    }

    fn of(kind: D3D_DRIVER_TYPE) -> Result<Card> {
        let (mut device, mut context) = (None, None);
        // SAFETY: both are valid places for the answers, and everything else is a constant of the system.
        unsafe {
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let device = device.ok_or(E_UNEXPECTED)?;
        let context: ID3D11DeviceContext = context.ok_or(E_UNEXPECTED)?;
        let guard: ID3D11Multithread = context.cast()?;
        let for_system: IDXGIDevice = device.cast()?;
        // SAFETY: both objects live. Windows draws into the pictures from a thread of its own, so its calls and ours have to take
        // turns.
        let for_pictures = unsafe {
            let _ = guard.SetMultithreadProtected(true); // says what it was before
            CreateDirect3D11DeviceFromDXGIDevice(&for_system)?
        };
        Ok(Card {
            for_pictures: for_pictures.cast()?,
            device,
            context,
        })
    }

    /// Something in memory that the card can write and openctrl can read.
    pub fn memory(&self, width: u32, height: u32) -> Result<Memory> {
        let about = D3D11_TEXTURE2D_DESC {
            Width: width.max(1),
            Height: height.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..D3D11_TEXTURE2D_DESC::default()
        };
        let mut texture = None;
        // SAFETY: the description lives during the call, and `texture` is a valid place for the answer.
        unsafe {
            self.device
                .CreateTexture2D(&about, None, Some(&mut texture))?
        };
        Ok(Memory {
            texture: texture.ok_or(E_UNEXPECTED)?,
            width: about.Width,
            height: about.Height,
        })
    }

    /// Copies this part of a picture of the screen into the corner of the memory, and returns how much of it there is. Nobody may ask
    /// for more than lies inside of both: Windows can take the card away for that, and then it ends all of openctrl, because a thread
    /// of its own still wants to draw.
    ///
    /// <https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11devicecontext-copysubresourceregion>
    pub fn copy(
        &self,
        picture: &IDirect3DSurface,
        part: Area,
        into: &Memory,
    ) -> Result<(u32, u32)> {
        let access: IDirect3DDxgiInterfaceAccess = picture.cast()?;
        let mut real = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: a picture of the screen is a texture, and `real` is a valid place for what it is like.
        let from = unsafe {
            let from: ID3D11Texture2D = access.GetInterface()?;
            from.GetDesc(&mut real);
            from
        };
        let side = |it: i32| u32::try_from(it).unwrap_or(0);
        let (left, top) = (side(part.left), side(part.top));
        let right = (side(part.right).min(real.Width)).min(left.saturating_add(into.width));
        let bottom = (side(part.bottom).min(real.Height)).min(top.saturating_add(into.height));
        if right <= left || bottom <= top {
            return Ok((0, 0));
        }
        let part = D3D11_BOX {
            left,
            top,
            front: 0,
            right,
            bottom,
            back: 1,
        };
        // SAFETY: both textures belong to this device and live during the call, and the part lies inside of both.
        unsafe {
            self.context
                .CopySubresourceRegion(&into.texture, 0, 0, 0, 0, &from, 0, Some(&part));
        }
        Ok((right - left, bottom - top))
    }

    /// Waits until the card has written it, and lets the pixels be read where they are.
    pub fn open_memory<'a>(
        &'a self,
        memory: &'a Memory,
        (width, height): (u32, u32),
    ) -> Result<Open<'a>> {
        let mut place = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: this texture is one that can be read, and `place` is a valid place for the answer.
        unsafe {
            (self.context).Map(&memory.texture, 0, D3D11_MAP_READ, 0, Some(&mut place))?;
        }
        Ok(Open {
            card: self,
            memory,
            place,
            size: (
                width.min(memory.width) as usize,
                height.min(memory.height) as usize,
            ),
        })
    }
}

/// Memory that can be read until this is dropped.
pub struct Open<'a> {
    card: &'a Card,
    memory: &'a Memory,
    place: D3D11_MAPPED_SUBRESOURCE,
    size: (usize, usize),
}

impl Open<'_> {
    pub fn surface(&self) -> Surface<'_> {
        let (width, height) = self.size;
        let line = self.place.RowPitch as usize;
        // There need not be a gap after the last row.
        let length = line * height.saturating_sub(1) + width * 4;
        let bytes = match self.place.pData.is_null() || height == 0 {
            true => &[][..],
            // SAFETY: Windows says that the rows lie there, and nobody writes them as long as this is open.
            false => unsafe { std::slice::from_raw_parts(self.place.pData.cast::<u8>(), length) },
        };
        Surface {
            bytes,
            line,
            width,
            height,
        }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        // SAFETY: it was opened by `open_memory`, and nobody reads it any more.
        unsafe { self.card.context.Unmap(&self.memory.texture, 0) };
    }
}

pub struct Memory {
    texture: ID3D11Texture2D,
    pub width: u32,
    pub height: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::IDXGISurface;
    use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11SurfaceFromDXGISurface;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Windows gives one more picture of the old size after a window has become larger. It needs no screen.
    #[test]
    fn nothing_beyond_a_picture_is_copied_and_the_card_stays() {
        let card = Card::open().unwrap();
        let small = card.memory(64, 48).unwrap();
        let small: IDXGISurface = small.texture.cast().unwrap();
        // SAFETY: this texture lives, and the system only wraps it.
        let small = unsafe { CreateDirect3D11SurfaceFromDXGISurface(&small) }.unwrap();
        let (small, memory) = (small.cast().unwrap(), card.memory(200, 30).unwrap());
        for (part, there) in [
            (area(0, 0, 852, 466), (64, 30)),
            (area(60, 40, 852, 466), (4, 8)),
            (area(64, 0, 852, 466), (0, 0)),
            (area(0, 0, 10, 20), (10, 20)),
        ] {
            assert_eq!(card.copy(&small, part, &memory).unwrap(), there, "{part:?}");
            assert!(card.open_memory(&memory, there).is_ok(), "{part:?}");
        }
    }

    /// Only for trying: what a copy of more than there is does to the card.
    #[test]
    #[ignore = "a question"]
    fn ask_what_a_copy_beyond_a_picture_does() {
        for (wide, high) in [(64, 48), (65, 49), (852, 466)] {
            let card = Card::open().unwrap();
            let (small, memory) = (card.memory(64, 48).unwrap(), card.memory(852, 466).unwrap());
            let part = D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: wide,
                bottom: high,
                back: 1,
            };
            // SAFETY: only a question, and the system may say no.
            let state = unsafe {
                card.context.CopySubresourceRegion(
                    &memory.texture,
                    0,
                    0,
                    0,
                    0,
                    &small.texture,
                    0,
                    Some(&part),
                );
                card.context.Flush();
                std::thread::sleep(std::time::Duration::from_millis(200));
                card.device.GetDeviceRemovedReason()
            };
            let opened = card.open_memory(&memory, (1, 1)).map(|_| ());
            println!("ASK a copy of {wide}x{high} out of 64x48: {state:?}, then {opened:?}");
        }
    }
}
