import { createGlobalState, useLocalStorage } from '@vueuse/core';
import { open } from '@tauri-apps/plugin-dialog';
import { EXECUTABLE_OS, getCurrentOS } from '@/constants/constants';

/** Program copied in place of the built-in dummy window. Empty when the built-in one is used. */
export const useCustomProgram = createGlobalState(() => {
    const customProgram = useLocalStorage('custom-program', '');

    async function chooseProgram() {
        const selected = await open({
            title: 'Choose a program',
            filters: getCurrentOS() === EXECUTABLE_OS.WINDOWS
                ? [{ name: 'Programs', extensions: ['exe'] }]
                : undefined,
        });
        if (selected) {
            customProgram.value = selected;
        }
    }

    return { customProgram, chooseProgram };
});
