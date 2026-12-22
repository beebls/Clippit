<script lang="ts">
	import OptionsWithCustomSelector from '../Primitives/OptionsWithCustomSelector.svelte';

	export let encoder: string | null = 'x264';
	const encoderOptions = [
		{ value: 'x264', text: 'H.264', subText: 'plays anywhere' },
		{ value: 'x265', text: 'H.265', subText: 'smaller, slow' }
	];
</script>

<div class="flex flex-col items-center justify-center">
	<span class="font-subheading text-2xl">Encoder</span>
	<OptionsWithCustomSelector
		options={encoderOptions}
		bind:chosenValue={encoder}
		hasCustomOption={false}
	/>
</div>
