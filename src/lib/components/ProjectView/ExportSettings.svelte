<script lang="ts">
	import AspectRatioSelector from '../Export/AspectRatioSelector.svelte';
	import BitrateSelector from '../Export/BitrateSelector.svelte';
	import DeleteButton from '../Export/DeleteButton.svelte';
	import EncoderSelector from '../Export/EncoderSelector.svelte';
	import ExportButton from '../Export/ExportButton.svelte';
	import ResolutionSelector from '../Export/ResolutionSelector.svelte';
	import ExportProgressModal from '../ExportProgressModal.svelte';

	let resolution: number | null = 0;
	let fileSize: number | null = 0;
	let aspectRatio: number | null = 0;
	let encoder: string | null = 'x264';
</script>

<div class="flex flex-col justify-center items-center px-2 gap-8">
	<ExportProgressModal />
	<span class="font-heading text-3xl">Export</span>
	<ResolutionSelector bind:chosenResolution={resolution} />
	<BitrateSelector bind:chosenFilesize={fileSize} />
	<AspectRatioSelector bind:aspectRatio />
	<EncoderSelector bind:encoder />
	<ExportButton {resolution} {fileSize} {aspectRatio} {encoder} />
	<DeleteButton />
</div>
