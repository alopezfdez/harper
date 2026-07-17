<script lang="ts">
import '../app.css';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { onMount } from 'svelte';
import { DesktopUpdater } from '$lib/DesktopUpdater';

let isSettings = false;
let isViewResolved = false;

function hasSettingsRoute() {
	return (
		new URLSearchParams(window.location.search).get('view') === 'settings' ||
		window.location.hash === '#settings'
	);
}

onMount(() => {
	void DesktopUpdater.maybeAutoUpdate();

	let currentWindowLabel = '';

	try {
		currentWindowLabel = getCurrentWindow().label;
	} catch {
		currentWindowLabel = '';
	}

	isSettings = currentWindowLabel === 'settings' || hasSettingsRoute();
	isViewResolved = true;

	if (isSettings) {
		document.body.classList.add('settings-view');
	}

	// The editor (harper-editor) themes via a `.dark` class rather than media
	// queries, so mirror the macOS appearance onto the root element live.
	const darkQuery = window.matchMedia('(prefers-color-scheme: dark)');
	const applyColorScheme = () => {
		document.documentElement.classList.toggle('dark', darkQuery.matches);
	};

	applyColorScheme();
	darkQuery.addEventListener('change', applyColorScheme);

	return () => {
		document.body.classList.remove('settings-view');
		darkQuery.removeEventListener('change', applyColorScheme);
	};
});
</script>

{#if isViewResolved}
  {#if isSettings}
    {#await import("$lib/settings/SettingsApp.svelte") then module}
      <svelte:component this={module.default} />
    {/await}
  {:else}
    {#await import("$lib/EditorView.svelte") then module}
      <svelte:component this={module.default} />
    {/await}
  {/if}
{/if}
