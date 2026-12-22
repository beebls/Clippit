<script lang="ts">
	import { goto } from '$app/navigation';
	import { currentProject } from '$lib/stores/currentProject';
	import { errors } from '$lib/stores/errorStore';
	import { invoke } from '@tauri-apps/api';
	import { ask } from '@tauri-apps/api/dialog';

	async function beginDelete() {
		const confirmed = await ask(
			`Move the original video to the trash?\n\n${$currentProject.fileName}`,
			{
				title: 'Delete video',
				type: 'warning'
			}
		);
		if (!confirmed) return;

		try {
			await invoke('remove_project', {
				fileName: $currentProject.fileName,
				projectHash: $currentProject.projectHash
			});
			goto('/');
		} catch (err: any) {
			$errors = [...$errors, err];
		}
	}
</script>

<button
	on:click={beginDelete}
	class="bg-errorContainer-light dark:bg-errorContainer-dark text-onErrorContainer-light dark:text-onErrorContainer-dark p-4 rounded-2xl w-32 font-2xl font-semibold"
	>Delete
</button>
