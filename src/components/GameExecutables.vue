<template>
    <div class="text-gray-500 dark:text-gray-400">
        <p v-if="isMac" class="mb-3 text-xs text-gray-500 dark:text-gray-400">
            A small game window opens while playing. Discord on macOS usually only detects apps with a visible window.
        </p>

        <h3 v-if="filteredExecutables.length > 0">
            Select an executable to launch:
        </h3>

        <p v-if="usingCrossPlatformFallback" class="text-xs mt-2 text-amber-600 dark:text-amber-400">
            No executable is registered for this game on your platform. Using the ones for other platforms as a fallback.
        </p>

        <p v-if="filteredExecutables.length === 0" class="text-sm mt-2 text-yellow-500">
            Discord doesn't list an executable for this game. If you know its path, add it below.
        </p>

        <div class="text-xs mt-2">
            <div v-for="(executable) in filteredExecutables" :key="executable.name"
                class="grid grid-cols-[auto_1fr_auto] gap-2 items-center mb-2 w-full">
                <div class="w-14 max-w-[80px]">
                    <div class="bg-gray-200 dark:bg-gray-700 rounded-full px-2 py-1 w-fit">
                        {{ executable.os }}
                    </div>
                </div>

                <!-- Sections / Breadcrumbs must fade when too long -->
                <div class="relative overflow-hidden" :title="executable.name">
                    <div class="flex flex-nowrap overflow-x-auto scrollbar-none max-w-full pr-4 fade-right">
                        <div v-for="(section, i) in splitExecutableName(executable)" :key="i"
                            class="text-center border border-gray-300 dark:border-gray-700 rounded-md px-2 py-1 mr-1 whitespace-nowrap">
                            <span>{{ section }}</span>
                        </div>
                    </div>
                </div>

                <div class="justify-self-end flex gap-2">
                    <button v-if="executable.is_custom && !executable.is_running" type="button"
                        class="text-red-300 hover:text-red-400 px-1"
                        title="Remove this path" aria-label="Remove this path"
                        @click="removeCustomExecutable(game, executable.name)">
                        ✕
                    </button>
                    <button class="text-white rounded-md px-3 py-1 disabled:opacity-60" :disabled="busy"
                    :class="[
                        {
                            'bg-blue-500 hover:bg-blue-600': !gameActions?.isExecutableRunning(executable),
                            'bg-red-500 hover:bg-red-600': gameActions?.isExecutableRunning(executable),
                        },
                    ]"
                        @click="handleClick($event, executable)"
                    >
                        {{ gameActions?.isExecutableRunning(executable) ? 'Stop' : folderMode === 'manual' ? 'Steps' : 'Play' }}
                    </button>
                </div>
            </div>
        </div>

        <!-- Steps to set the game up by hand -->
        <div v-if="folderMode === 'manual' && manualExecutable" class="mt-2 p-3 text-sm border border-gray-300 dark:border-gray-600 rounded-lg">
            <h4 class="font-medium text-gray-800 dark:text-white mb-2">Set it up yourself</h4>
            <ol class="list-decimal list-inside space-y-2">
                <li v-if="getExecutablePath(manualExecutable)">
                    Rename or create the folder:
                    <button type="button" title="Copy" class="font-mono text-xs break-all underline text-left"
                        @click="copy(getExecutablePath(manualExecutable))">{{ getExecutablePath(manualExecutable) }}</button>
                </li>
                <li>
                    Put your program in it and rename it to:
                    <button type="button" title="Copy" class="font-mono text-xs break-all underline text-left"
                        @click="copy(getFilename(manualExecutable)!)">{{ getFilename(manualExecutable) }}</button>
                </li>
                <li>Open the program and leave it running.</li>
            </ol>
            <p class="text-xs mt-2" role="status">{{ copied ? 'Copied' : 'Click a name to copy it.' }}</p>
        </div>

        <fieldset class="mt-4 text-sm">
            <legend>When I press Play:</legend>
            <label v-for="option in folderOptions" :key="option.mode" class="flex items-center gap-2 mt-1">
                <input v-model="folderMode" type="radio" name="folder-mode" :value="option.mode" />
                {{ option.label }}
            </label>
            <div v-if="folderMode === 'rename'" class="flex flex-wrap items-center gap-2 mt-2">
                <span class="font-mono text-xs break-all">{{ customFolder || 'No folder chosen' }}</span>
                <button type="button" class="px-2 py-1 text-xs bg-gray-200 dark:bg-gray-600 hover:bg-gray-300 dark:hover:bg-gray-500 text-gray-700 dark:text-white rounded-md"
                    @click="chooseFolder">
                    Choose folder
                </button>
            </div>
        </fieldset>

        <form class="mt-4" @submit.prevent="addExecutable">
            <label for="custom-executable" class="text-sm">Add an executable path</label>
            <div class="flex gap-2 mt-1">
                <input id="custom-executable" v-model="newExecutable" type="text"
                    placeholder="Game Folder/Binaries/Win64/game.exe"
                    class="min-w-0 flex-1 px-2 py-1 text-sm border border-gray-300 dark:border-gray-600 rounded-md dark:bg-gray-700 dark:text-white" />
                <button type="submit" class="px-3 py-1 text-sm bg-indigo-600 hover:bg-indigo-700 text-white rounded-md">
                    Add
                </button>
            </div>
            <p v-if="addError" class="text-xs mt-1 text-red-500" role="alert">{{ addError }}</p>
        </form>

        <div v-if="folderMode !== 'manual'" class="mt-4 text-sm">
            <div class="flex flex-wrap items-center gap-2">
                <span>Program to run:</span>
                <span class="font-mono text-xs break-all" :title="customProgram">
                    {{ customProgram ? customProgram.split(/[\\/]/).pop() : 'Built-in window' }}
                </span>
                <button type="button" class="px-2 py-1 text-xs bg-gray-200 dark:bg-gray-600 hover:bg-gray-300 dark:hover:bg-gray-500 text-gray-700 dark:text-white rounded-md"
                    @click="chooseProgram">
                    Choose program
                </button>
                <button v-if="customProgram" type="button" class="text-xs text-red-300 hover:text-red-400"
                    @click="customProgram = ''">
                    Use built-in
                </button>
            </div>
            <p class="text-xs mt-1">
                Your program is copied to the game's folder and file name. The original isn't changed.
            </p>
        </div>
    </div>
</template>

<script setup lang="ts">
import { EXECUTABLE_OS, GameActionsKey, getCurrentOS, isMacOS } from '@/constants/constants';
import { GameActionsProvider, type Game, type GameExecutable } from '@/types/types';
import { path } from '@tauri-apps/api';
import { computed, inject, ref, watch } from 'vue';
import { useCustomExecutables } from '@/composables/custom-executables';
import { useCustomProgram } from '@/composables/custom-program';
import { type FolderMode, useGameFolder } from '@/composables/game-folder';
import { useClipboard } from '@vueuse/core';
import { isValidPath, normalizeExecutablePath } from '@/utils/executable-path';

const props = defineProps<{
    game: Game
    /** A program is being started or stopped. */
    busy: boolean
}>();

const emit = defineEmits<{
    play: [{game: Game, executable: GameExecutable}]
    stop: [{game: Game, executable: GameExecutable}]
    install_and_play: [{game: Game, executable: GameExecutable}]
}>();

const gameActions = inject<GameActionsProvider>(GameActionsKey);

const { addCustomExecutable, removeCustomExecutable } = useCustomExecutables();
const { customProgram, chooseProgram } = useCustomProgram();
const { folderMode, customFolder, chooseFolder } = useGameFolder();
const { copy, copied } = useClipboard({ legacy: true });

const folderOptions: { mode: FolderMode; label: string }[] = [
    { mode: 'create', label: 'Create a new folder' },
    { mode: 'rename', label: 'Rename a folder I choose' },
    { mode: 'manual', label: 'Tell me how to do it myself' },
];
const manualExecutable = ref<GameExecutable | null>(null);

const newExecutable = ref('');
const addError = ref('');

watch(() => props.game.uid, () => {
    newExecutable.value = '';
    addError.value = '';
    manualExecutable.value = null;
});

function addExecutable() {
    try {
        const name = normalizeExecutablePath(newExecutable.value, currentPlatform);
        addCustomExecutable(props.game, name, currentPlatform);
        newExecutable.value = '';
        addError.value = '';
    } catch (error) {
        addError.value = (error as Error).message;
    }
}

const validExecutables = computed(() =>
    props.game.executables.filter(executable => isValidPath(executable.name))
);

const currentPlatform = getCurrentOS();

const isMac = isMacOS();

const filteredExecutables = computed(() => {
    const custom = validExecutables.value.filter(executable => executable.is_custom);
    const listed = validExecutables.value.filter(executable => !executable.is_custom);
    const platformMatches = listed.filter(
        executable => executable.os === currentPlatform
    );

    return [...custom, ...(platformMatches.length > 0 ? platformMatches : listed)];
});

const usingCrossPlatformFallback = computed(() => {
    if (validExecutables.value.length === 0) {
        return false;
    }

    return !validExecutables.value.some(executable => executable.os === currentPlatform);
    // return props.game.executables.filter(executable => {
    //     // Filter for current platform only
    //     return executable.os === currentPlatform && !isValidPath(executable.name);
    // });
});

function splitExecutableName(executable: GameExecutable) {
    const allSections = executable.name.split(/\\|\//);
    
    const last = executable.name.split(/\\|\//).pop();
    // remove file extension if there was none, just return the last section
    const name = last?.split('.').slice(0, -1).join('.') || last;
    return [
        ...allSections.slice(0, -1),
        name,
    ];
}

function getExecutablePath(executable: GameExecutable) {
    const allSections = executable.name.split(/\\|\//);
    const last = executable.name.split(/\\|\//).pop();
    // remove file extension if there was none, just return the last section
    const name = last?.split('.').slice(0, -1).join('.') || last;
    return [
        ...allSections.slice(0, -1)
    ].join(path.sep())
}

function getFilename(executable: GameExecutable) {
    const last = executable.name.split(/\\|\//).pop();
    // remove file extension if there was none, just return the last section
    return last;
}

function handleClick(event: MouseEvent, executable: GameExecutable) {
    // The second click of a double-click would stop what the first one started
    if (event.detail <= 1) {
        handleLaunch(executable);
    }
}

function handleLaunch(executable: GameExecutable) {
    // Handle the launch logic here
    console.log('Launching game:', props.game);
    if(executable.is_running) {
        emit('stop', {
            game: props.game,
            executable: {
                path: getExecutablePath(executable),
                segments: splitExecutableName(executable).length,
                filename: getFilename(executable),
                ...executable
            },
        });
    } else if (folderMode.value === 'manual') {
        manualExecutable.value = executable;
    } else {
        if (!gameActions?.isGameExecutableInstalled(executable)) {
            emit('install_and_play', {
                game: props.game,
                executable: {
                    path: getExecutablePath(executable),
                    segments: splitExecutableName(executable).length,
                    filename: getFilename(executable),
                    ...executable
                },
            });
        } else {
            emit('play', {
                game: props.game,
                executable: {
                    path: getExecutablePath(executable),
                    segments: splitExecutableName(executable).length,
                    filename: getFilename(executable),
                    ...executable
                },
            });
        }
     
    }
    
}

</script>

<style scoped>
.fade-right {
    -webkit-mask-image: linear-gradient(to right, black 85%, transparent 100%);
    mask-image: linear-gradient(to right, black 85%, transparent 100%);
}

.scrollbar-none {
    scrollbar-width: none;
    -ms-overflow-style: none;
}

.scrollbar-none::-webkit-scrollbar {
    display: none;
}
</style>
