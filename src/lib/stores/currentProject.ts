import { writable } from 'svelte/store';

export interface CurrentProject {
	fileName: string;
	projectHash: string;
	startTime: number;
	endTime: number;
	/** 0 until the video has loaded, same for the width and height */
	duration: number;
	videoWidth: number;
	videoHeight: number;
	volumes: number[];
	globalVolume: number;
	isExporting: boolean;
}

export const defaultProject = {
	fileName: '',
	projectHash: '',
	startTime: 0,
	endTime: 0,
	duration: 0,
	videoWidth: 0,
	videoHeight: 0,
	globalVolume: 1,
	volumes: [],
	isExporting: false
};

export const currentProject = writable<CurrentProject>({ ...defaultProject });
