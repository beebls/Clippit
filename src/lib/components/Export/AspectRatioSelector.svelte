<script lang="ts">
	import { currentProject } from '$lib/stores/currentProject';
	import OptionsWithCustomSelector from '../Primitives/OptionsWithCustomSelector.svelte';

	export let aspectRatio: number | null = 0;

	const widescreen = 16 / 9;
	const aspectRatioOptions = [
		{ value: 0, text: 'Original' },
		{ value: widescreen, text: '16 : 9', subText: 'black bars' }
	];

	// The margin is for videos like 1366x768, which are only 16:9 after rounding
	$: isNarrow =
		$currentProject.videoHeight > 0 &&
		$currentProject.videoWidth / $currentProject.videoHeight < widescreen - 0.01;
</script>

{#if isNarrow}
	<div class="flex flex-col items-center justify-center">
		<span class="font-subheading text-2xl">Aspect Ratio</span>
		<OptionsWithCustomSelector
			options={aspectRatioOptions}
			bind:chosenValue={aspectRatio}
			hasCustomOption={false}
		/>
	</div>
{/if}
