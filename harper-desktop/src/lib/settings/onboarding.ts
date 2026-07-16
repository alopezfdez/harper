import { writable } from 'svelte/store';
import { Client } from '$lib/client';

/**
 * Whether the user has finished (or dismissed) the Getting Started flow.
 * Shared across the sidebar, the Getting Started page, and the General page so
 * they all stay in sync without re-querying the backend.
 */
export const onboardingComplete = writable(false);

export async function loadOnboardingComplete(): Promise<void> {
	try {
		onboardingComplete.set(await Client.getOnboardingComplete());
	} catch (error) {
		console.error('Unable to load onboarding state.', error);
	}
}

export async function setOnboardingComplete(value: boolean): Promise<void> {
	onboardingComplete.set(value);

	try {
		await Client.setOnboardingComplete(value);
	} catch (error) {
		console.error('Unable to save onboarding state.', error);
	}
}
