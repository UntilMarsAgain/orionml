/* OrionML standard browser behavior for tabs and collapsible navboxes. */
(function () {
  if (typeof document === 'undefined') return;

  function closestGroup(element) {
    var current = element.parentElement;
    while (current) {
      if (current.hasAttribute && current.hasAttribute('data-mdpp-group')) {
        return current;
      }
      current = current.parentElement;
    }
    return null;
  }

  function initVariantsGroup(group) {
    if (group.dataset.mdppBound === 'true') return;
    group.dataset.mdppBound = 'true';
    if (group.dataset.mdppControl !== 'choice') return;

    var buttons = Array.prototype.slice.call(
      group.querySelectorAll('[data-mdpp-option]')
    ).filter(function (button) {
      return closestGroup(button) === group;
    });
    var panels = Array.prototype.slice.call(
      group.querySelectorAll('[data-mdpp-panel]')
    ).filter(function (panel) {
      return closestGroup(panel) === group;
    });
    var onClass = group.dataset.mdppOnClass || '';

    function select(value, silent) {
      var changed = group.dataset.mdppValue !== value;
      group.dataset.mdppValue = value;
      buttons.forEach(function (button) {
        var selected = button.dataset.mdppOption === value;
        button.setAttribute('aria-selected', selected ? 'true' : 'false');
        if (onClass) button.classList.toggle(onClass, selected);
      });
      panels.forEach(function (panel) {
        if (panel.dataset.mdppPanel === value) {
          panel.removeAttribute('hidden');
        } else {
          panel.setAttribute('hidden', 'hidden');
        }
      });
      if (changed && !silent) {
        group.dispatchEvent(new CustomEvent('orionml:variantchange', {
          bubbles: true,
          detail: { group: group.dataset.mdppGroup, value: value }
        }));
      }
    }

    buttons.forEach(function (button) {
      button.addEventListener('click', function () {
        select(button.dataset.mdppOption, false);
      });
    });

    var initial = group.dataset.mdppDefault || (buttons[0] && buttons[0].dataset.mdppOption) || '';
    select(initial, true);
  }

  function initNavbox(navbox) {
    if (navbox.dataset.mdppNavboxBound === 'true') return;
    var toggle = navbox.querySelector(':scope > .mdpp-navbox__bar > .mdpp-navbox__toggle');
    if (!toggle) return;
    navbox.dataset.mdppNavboxBound = 'true';
    var body = navbox.querySelector(':scope > .mdpp-navbox__body');

    function apply(collapsed) {
      navbox.dataset.mdppState = collapsed ? 'collapsed' : 'expanded';
      toggle.setAttribute('aria-expanded', collapsed ? 'false' : 'true');
      var show = toggle.dataset.mdppLabelShow || '显示';
      var hide = toggle.dataset.mdppLabelHide || '隐藏';
      toggle.textContent = collapsed ? show : hide;
      if (body) {
        if (collapsed) body.setAttribute('hidden', 'hidden');
        else body.removeAttribute('hidden');
      }
    }

    toggle.addEventListener('click', function () {
      apply(navbox.dataset.mdppState !== 'collapsed');
    });
    apply(navbox.dataset.mdppState === 'collapsed');
  }

  function init(root) {
    var scope = root || document;
    scope.querySelectorAll('[data-mdpp-group]').forEach(initVariantsGroup);
    scope.querySelectorAll('.mdpp-navbox').forEach(initNavbox);
  }

  if (typeof window !== 'undefined') {
    window.OrionML = window.OrionML || {};
    window.OrionML.init = init;
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', function () { init(document); });
  } else {
    init(document);
  }
})();
