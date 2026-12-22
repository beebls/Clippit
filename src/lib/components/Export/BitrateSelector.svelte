<script lang="ts">
	import OptionsWithCustomSelector from '../Primitives/OptionsWithCustomSelector.svelte';

	export let chosenFilesize: number | null = 0;
	const fileSizeOptions = [
		{ value: 0, text: 'Original' },
		{ value: 10, text: '10MB' },
		{ value: 25, text: '25MB' }
	];
</script>

<div class="flex flex-col items-center justify-center">
	<span class="font-subheading text-2xl">Max File Size</span>
	<OptionsWithCustomSelector
		options={fileSizeOptions}
		bind:chosenValue={chosenFilesize}
		customValueAnnotation="MB"
	/>
</div>
