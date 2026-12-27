use super::*;

#[test]
fn task_lists_render_disabled_checkboxes_and_list_classes() {
    assert_eq!(
        render("- [ ] 未完成\n- [x] 已完成\n- [X] 大写\n- 普通\n"),
        concat!(
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> 未完成</li>\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 已完成</li>\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 大写</li>\n",
            "<li>普通</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("1. [x] 有序任务\n2. 普通项\n"),
        concat!(
            "<ol class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 有序任务</li>\n",
            "<li>普通项</li>\n",
            "</ol>\n",
        )
    );
    assert_eq!(
        render("- 普通\n- 项\n"),
        "<ul>\n<li>普通</li>\n<li>项</li>\n</ul>\n"
    );
}

#[test]
fn task_list_items_support_loose_lists_nested_lists_and_empty_items() {
    assert_eq!(
        render("- [ ] 第一项\n\n- [x] 第二项\n"),
        concat!(
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\">\n",
            "<p><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> 第一项</p>\n",
            "</li>\n",
            "<li class=\"task-list-item\">\n",
            "<p><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 第二项</p>\n",
            "</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("- [x] 父项\n  - [ ] 子项\n"),
        concat!(
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 父项\n",
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> 子项</li>\n",
            "</ul>\n</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("- [ ]\n- [x]\n"),
        concat!(
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled></li>\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked></li>\n",
            "</ul>\n",
        )
    );
}

#[test]
fn gitlab_inapplicable_tasks_render_distinctly() {
    assert_eq!(
        render("- [~] 不适用\n- [ ] 未完成\n"),
        concat!(
            "<ul class=\"contains-task-list\">\n",
            "<li class=\"task-list-item task-list-item--inapplicable\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled data-orionml-task=\"inapplicable\"> 不适用</li>\n",
            "<li class=\"task-list-item\"><input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> 未完成</li>\n",
            "</ul>\n",
        )
    );
}

#[test]
fn invalid_task_markers_stay_plain_list_items() {
    let html = render("- [y] 不是任务\n- [] 不是任务\n- [ ]不是任务\n- [x]没有空格\n");
    assert!(!html.contains("contains-task-list"), "{html}");
    assert!(!html.contains("task-list-item"), "{html}");
    assert!(!html.contains("type=\"checkbox\""), "{html}");
    assert!(html.contains("[y] 不是任务"), "{html}");
}

#[test]
fn task_lists_work_inside_containers_and_templates() {
    let html = render(concat!(
        "> - [ ] 引用里的任务\n\n",
        "::callout type=note:\n  - [x] 模板里的任务\n",
    ));
    assert!(html.contains("contains-task-list"), "{html}");
    assert!(
        html.contains(
            "<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled> 引用里的任务"
        ),
        "{html}"
    );
    assert!(
        html.contains("<input type=\"checkbox\" class=\"task-list-item-checkbox\" disabled checked> 模板里的任务"),
        "{html}"
    );
}
