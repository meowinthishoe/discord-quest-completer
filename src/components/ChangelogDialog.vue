<script setup lang="ts">
import { useTemplateRef, watch } from 'vue';
import { useChangelog } from '@/composables/changelog';

const { news, markAsSeen } = useChangelog();
const dialogRef = useTemplateRef<HTMLDialogElement>('dialogRef');

watch(news, entries => {
    if (entries.length > 0) {
        dialogRef.value?.showModal();
    }
}, { flush: 'post' });
</script>

<template>
    <dialog ref="dialogRef" aria-labelledby="changelog-title" @close="markAsSeen"
        class="m-auto w-full max-w-lg max-h-[80vh] overflow-y-auto p-6 rounded-lg border border-gray-300 dark:border-gray-600
        bg-white dark:bg-gray-800 text-gray-700 dark:text-gray-300 backdrop:bg-black/70">
        <h2 id="changelog-title" class="text-xl font-bold text-gray-900 dark:text-white">What's new</h2>
        <section v-for="entry in news" :key="entry.version" class="mt-4">
            <h3 class="font-medium text-gray-900 dark:text-white">Version {{ entry.version }}</h3>
            <ul class="mt-1 list-disc pl-5 space-y-1 text-sm">
                <li v-for="change in entry.changes" :key="change">{{ change }}</li>
            </ul>
        </section>
        <form method="dialog" class="mt-6 text-right">
            <button class="px-4 py-1 text-sm bg-indigo-600 hover:bg-indigo-700 text-white rounded-md">OK</button>
        </form>
    </dialog>
</template>
