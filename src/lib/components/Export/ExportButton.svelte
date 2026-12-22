<script lang="ts">
	import { currentProject } from '$lib/stores/currentProject';
	import { errors } from '$lib/stores/errorStore';
	import { invoke } from '@tauri-apps/api';
	import { save } from '@tauri-apps/api/dialog';

	// These are null if a custom option is selected, but not filled in
	export let resolution: number | null;
	export let fileSize: number | null;
	export let aspectRatio: number | null;
	export let encoder: string | null;

	$: ready = [resolution, fileSize, aspectRatio, encoder].every((setting) => setting !== null);

	async function beginExport() {
		const outputPath = await save({ filters: [{ name: 'Video', extensions: ['mp4'] }] });
		if (!outputPath) return;
		$currentProject.isExporting = true;
		await invoke('export_project', {
			projectHash: $currentProject.projectHash,
			startTime: $currentProject.startTime,
			endTime: $currentProject.endTime,
			audioVolumes: $currentProject.volumes.map((e) => e / 100),
			outputFile: outputPath,
			newHeight: resolution,
			newMegabytes: fileSize,
			encoderType: encoder,
			newAspect: aspectRatio
		}).catch((err) => {
			$errors = [...$errors, err];
		});
		$currentProject.isExporting = false;
	}
</script>

<button
	on:click={beginExport}
	disabled={!ready}
	title={ready ? '' : 'Fill in the custom value first'}
	class="disabled:opacity-40 bg-primaryContainer-light dark:bg-primaryContainer-dark text-onPrimaryContainer-light dark:text-onPrimaryContainer-dark p-4 rounded-2xl w-32 font-2xl font-semibold"
	>Export
</button>
