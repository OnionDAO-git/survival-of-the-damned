// Optional, same-origin organizer entry. Ordinary spectators (including smoke tests)
// do not get a prompt. No form submission, URL parameter or Web Storage for the secret.
(() => {
    const p = new URLSearchParams(location.search);
    if (p.get('caster') !== '1' || p.get('broadcast') !== '1') return;
    window.__sotdCasterWaiting = true;
    const dialog = document.createElement('dialog');
    const note = document.createElement('p');
    dialog.append(note);
    document.body.append(dialog);
    if (location.protocol !== 'https:' || p.has('server')) {
        note.textContent = 'Private caster entry requires the same-origin HTTPS game page.';
    } else {
        note.textContent = 'Caster credential';
        const input = document.createElement('input');
        input.type = 'password';
        input.autocomplete = 'off';
        input.maxLength = 32;
        input.setAttribute('aria-label', note.textContent);
        const submit = document.createElement('button');
        submit.textContent = 'Enter watch-only feed';
        function accept() {
            if (!/^[0-9a-fA-F]{32}$/.test(input.value)) {
                note.textContent = 'Enter the 32-character hex credential from the organizer.';
                return;
            }
            // Read by wasm only for a same-origin wss registration. Retained in page memory
            // across a connection retry; discarded on navigation/reload.
            Object.defineProperty(window, '__sotdCasterValue', { value: input.value });
            input.value = '';
            window.__sotdCasterWaiting = false;
            dialog.remove();
        }
        submit.onclick = accept;
        input.onkeydown = e => { if (e.key === 'Enter') accept(); };
        dialog.append(input, submit);
    }
    dialog.oncancel = e => e.preventDefault();
    dialog.showModal();
})();
