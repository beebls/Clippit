<script lang="ts">
	import { currentProject } from '$lib/stores/currentProject';
	import OptionsWithCustomSelector from '../Primitives/OptionsWithCustomSelector.svelte';

	export let chosenResolution: number | null = 0;

	const commonHeights = [2160, 1440, 1080, 720, 480, 360];

	$: videoHeight = $currentProject.videoHeight;
	$: videoHeightOptions = [
		{ value: 0, text: 'Original', subText: `${videoHeight}p` },
		...commonHeights
			.filter((height) => height < videoHeight)
			.slice(0, 2)
			.map((height) => ({ value: height, text: `${height}p` }))
	];
</script>

<div class="flex flex-col items-center justify-center">
	<span class="font-subheading text-2xl">Resolution</span>
	<OptionsWithCustomSelector
		options={videoHeightOptions}
		bind:chosenValue={chosenResolution}
		customValueAnnotation="p"
		wholeNumbers
	/>
</div>
