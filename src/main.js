import { createApp } from 'vue'
import App from './App.vue'
import { installRipple } from './ripple'
import './style.css'

installRipple()
createApp(App).mount('#app')
