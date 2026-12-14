import { defineModule } from '@qordia/module';

export default defineModule({
  async activate({ fdc3, window }) {
    await fdc3.joinUserChannel('fdc3.channel.1');
    await fdc3.addContextListener(null, (context) => {
      document.body.append(JSON.stringify(context));
    });
    await window.show();
  },
});
