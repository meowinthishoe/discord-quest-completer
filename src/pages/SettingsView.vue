<script setup lang="ts">
import { ref } from 'vue';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { EXECUTABLE_OS, getCurrentOS } from '@/constants/constants';

const RELEASES_URL = 'https://github.com/meowinthishoe/discord-quest-completer/releases';
const NEW_TOKEN_URL = 'https://github.com/settings/personal-access-tokens/new';

const canInstall = getCurrentOS() === EXECUTABLE_OS.WINDOWS;

const version = ref('');
const update = ref<{ version: string; notes: string } | null>(null);
const busy = ref<'checking' | 'installing' | null>(null);
const status = ref('');
const error = ref('');

const token = ref('');
const hasToken = ref(false);
const tokenError = ref('');

getVersion().then(value => version.value = value);
loadTokenState();

async function loadTokenState() {
    try {
        hasToken.value = await invoke<boolean>('has_update_token');
    } catch (e) {
        tokenError.value = String(e);
    }
}

async function checkForUpdate() {
    busy.value = 'checking';
    status.value = '';
    error.value = '';
    update.value = null;
    try {
        update.value = await invoke('check_for_update');
        status.value = update.value
            ? `Version ${update.value.version} is available.`
            : 'You have the newest version.';
    } catch (e) {
        error.value = String(e);
    } finally {
        busy.value = null;
    }
}

async function installUpdate() {
    busy.value = 'installing';
    error.value = '';
    try {
        // The app restarts when this succeeds
        await invoke('install_update');
    } catch (e) {
        error.value = String(e);
        busy.value = null;
    }
}

async function saveToken() {
    tokenError.value = '';
    try {
        await invoke('save_update_token', { token: token.value });
        token.value = '';
        hasToken.value = true;
    } catch (e) {
        tokenError.value = String(e);
    }
}

async function removeToken() {
    tokenError.value = '';
    try {
        await invoke('remove_update_token');
        hasToken.value = false;
    } catch (e) {
        tokenError.value = String(e);
    }
}
</script>

<template>
    <div class="container mx-auto px-4 py-8 max-w-2xl space-y-6 text-gray-500 dark:text-gray-400">
        <h1 class="text-3xl font-bold text-gray-900 dark:text-white text-center">Settings</h1>

        <section class="bg-white dark:bg-gray-800 p-4 rounded-lg shadow space-y-3">
            <h2 class="text-xl font-bold text-gray-900 dark:text-white">Updates</h2>
            <p class="text-sm">Current version: {{ version }}</p>
            <div class="flex flex-wrap gap-2">
                <button type="button" :disabled="busy !== null" @click="checkForUpdate"
                    class="px-3 py-1 text-sm bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 text-white rounded-md">
                    {{ busy === 'checking' ? 'Checking...' : 'Check for updates' }}
                </button>
                <button v-if="update && canInstall" type="button" :disabled="busy !== null" @click="installUpdate"
                    class="px-3 py-1 text-sm bg-green-600 hover:bg-green-700 disabled:opacity-60 text-white rounded-md">
                    {{ busy === 'installing' ? 'Installing...' : 'Install and restart' }}
                </button>
                <button type="button" @click="openUrl(RELEASES_URL)"
                    class="px-3 py-1 text-sm bg-gray-200 dark:bg-gray-600 hover:bg-gray-300 dark:hover:bg-gray-500 text-gray-700 dark:text-white rounded-md">
                    Open releases page
                </button>
            </div>
            <p v-if="status" class="text-sm" role="status">{{ status }}</p>
            <p v-if="error" class="text-sm text-red-500" role="alert">{{ error }}</p>
            <pre v-if="update?.notes" class="text-xs whitespace-pre-wrap max-h-48 overflow-y-auto">{{ update.notes }}</pre>
        </section>

        <section class="bg-white dark:bg-gray-800 p-4 rounded-lg shadow space-y-3">
            <h2 class="text-xl font-bold text-gray-900 dark:text-white">GitHub token</h2>
            <p class="text-sm">
                Needed to get updates while the repository is private. Use a token that can only read this
                repository (Contents: Read-only).
                <button type="button" class="underline" @click="openUrl(NEW_TOKEN_URL)">Create a token</button>
            </p>
            <div v-if="hasToken" class="flex items-center gap-3 text-sm">
                <span class="text-green-600">A token is saved.</span>
                <button type="button" class="text-red-400 hover:text-red-500" @click="removeToken">Remove token</button>
            </div>
            <form v-else class="flex gap-2" @submit.prevent="saveToken">
                <input v-model="token" type="password" autocomplete="off" aria-label="GitHub token"
                    placeholder="github_pat_..."
                    class="min-w-0 flex-1 px-2 py-1 text-sm border border-gray-300 dark:border-gray-600 rounded-md dark:bg-gray-700 dark:text-white" />
                <button type="submit" class="px-3 py-1 text-sm bg-indigo-600 hover:bg-indigo-700 text-white rounded-md">
                    Save
                </button>
            </form>
            <p v-if="tokenError" class="text-sm text-red-500" role="alert">{{ tokenError }}</p>
        </section>
    </div>
</template>
