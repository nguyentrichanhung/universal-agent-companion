import { RoseController } from './controller';
import { createStage } from './stage';
import { loadLips } from './lips';

export async function createAvatar(canvas: HTMLCanvasElement) {
  const rose = new RoseController(await createStage(canvas));
  return {
    rose, canvas,
    speaking(audio: HTMLAudioElement, url: string, clap: boolean) {
      void rose.speak(audio, loadLips(url), clap);
    },
    dispose() {
      rose.dispose();
      canvas.remove();
    },
  };
}
