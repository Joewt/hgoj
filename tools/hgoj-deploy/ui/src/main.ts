import { createApp } from 'vue'
import App from './App.vue'
import './styles/app.css'
import { applyTheme, bootstrap } from './store'

applyTheme()
createApp(App).mount('#app')
void bootstrap()
