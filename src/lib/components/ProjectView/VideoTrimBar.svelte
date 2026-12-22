<script lang="ts">
	import { currentProject } from '$lib/stores/currentProject';
	import { onDestroy } from 'svelte';

	// Has to match the w-4 on both handles
	const handleWidth = 16;
	const minClipLength = 0.1;

	export let playing: boolean;
	export let pause: () => void;
	export let seek: (time: number) => void;
	export let videoRef: HTMLVideoElement;

	let trackRef: HTMLDivElement;
	let fullWidth: number = 0;

	// The selected times are the source of truth, and all positions follow from them.
	// The video spans the space between the handles when they are fully apart.
	$: duration = $currentProject.duration || 1;
	$: usableWidth = Math.max(fullWidth - handleWidth * 2, 0);
	$: endRight = (1 - $currentProject.endTime / duration) * usableWidth;
	$: playHeadLeft = handleWidth + (playHeadTime / duration) * usableWidth;

	// Only exported so that the audio tracks can line up with the video
	export let startLeft: number = 0;
	export let trackWidth: number = 0;
	export let trackOffset: number = handleWidth;
	$: startLeft = ($currentProject.startTime / duration) * usableWidth;
	$: trackWidth = usableWidth - startLeft - endRight;
	$: trackOffset = handleWidth;

	let playHeadTime: number = 0;

	function clamp(value: number, min: number, max: number) {
		return Math.min(Math.max(value, min), max);
	}

	function timeAt(clientX: number) {
		const position = clientX - trackRef.getBoundingClientRect().left - handleWidth;
		return clamp((position / usableWidth) * duration, 0, duration);
	}

	function moveTo(time: number) {
		playHeadTime = time;
		seek(time);
	}

	function startDrag(evt: PointerEvent, handle: 'startTime' | 'endTime') {
		if (playing) pause();
		const initialX = evt.clientX;
		const initialTime = $currentProject[handle];

		function onMove(evt: PointerEvent) {
			const time = initialTime + ((evt.clientX - initialX) / usableWidth) * duration;
			if (handle === 'startTime') {
				const latest = Math.max($currentProject.endTime - minClipLength, 0);
				$currentProject.startTime = clamp(time, 0, latest);
			} else {
				const earliest = Math.min($currentProject.startTime + minClipLength, duration);
				$currentProject.endTime = clamp(time, earliest, duration);
			}
		}
		function onUp() {
			window.removeEventListener('pointermove', onMove);
			window.removeEventListener('pointerup', onUp);

			const { startTime, endTime } = $currentProject;
			const outside = videoRef.currentTime < startTime || videoRef.currentTime > endTime;
			if (handle === 'startTime' || outside) moveTo(startTime);
		}
		window.addEventListener('pointermove', onMove);
		window.addEventListener('pointerup', onUp);
	}

	let animationFrame: number;
	function followVideo() {
		if (!playing) return;
		playHeadTime = videoRef.currentTime;
		if (videoRef.ended || playHeadTime > $currentProject.endTime) {
			pause();
			moveTo($currentProject.startTime);
			return;
		}
		animationFrame = requestAnimationFrame(followVideo);
	}
	$: if (playing) followVideo();
	onDestroy(() => cancelAnimationFrame(animationFrame));
</script>

<div
	bind:this={trackRef}
	bind:clientWidth={fullWidth}
	class="w-full h-12 relative rounded-xl bg-containers-6-light dark:bg-containers-6-dark"
>
	<!-- svelte-ignore a11y-no-static-element-interactions -->
	<!-- svelte-ignore a11y-click-events-have-key-events -->
	<div
		on:click={(evt) => moveTo(timeAt(evt.clientX))}
		class="bg-primaryContainer-light dark:bg-primaryContainer-dark border-4 border-l-0 border-r-0 border-primary-light dark:border-primary-dark h-12 absolute top-0"
		style={`width: ${trackWidth + 6}px; left: calc(${startLeft}px + ${trackOffset}px)`}
	/>
	<div
		class="bg-primary-light dark:bg-primary-dark w-4 h-full absolute top-0 cursor-pointer rounded-l-xl flex items-center justify-end"
		style={`left: ${startLeft}px`}
		on:pointerdown={(evt) => startDrag(evt, 'startTime')}
	>
		<div
			class="bg-primaryContainer-dark h-10 float-right w-2 border-r-0 rounded-xl translate-x-1/2"
		/>
	</div>

	<div
		class="bg-primary-light dark:bg-primary-dark w-4 h-full absolute top-0 cursor-pointer rounded-r-xl flex items-center"
		style={`right: ${endRight}px`}
		on:pointerdown={(evt) => startDrag(evt, 'endTime')}
	>
		<div
			class="bg-primaryContainer-dark h-10 float-right w-2 border-r-0 rounded-xl -translate-x-1/2"
		/>
	</div>
	<div class="w-1 h-12 absolute top-0 z-50 pointer-events-none" style={`left: ${playHeadLeft}px`}>
		<div class="relative w-full h-full bg-secondary-light dark:bg-secondary-dark">
			<div
				class="absolute left-1/2 -translate-x-1/2 w-0 -top-1 z-50 h-0 border-l-8 border-r-8 border-t-8 border-l-transparent border-r-transparent border-t-secondary-light dark:border-t-secondary-dark"
			/>
		</div>
	</div>
</div>
