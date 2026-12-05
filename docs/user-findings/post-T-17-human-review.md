# human review t15, t16 and t17.

When browsing a project the folder icon doesn't align correctly with the folder/file name. Looks like the name is a bit high up compared to the folder/file icon. 

When adding a new file, create a text-field where the user writes the file name in the projects panel. should look like it does when you add a new file or folder in VSCode.

Switching dark/light or follow omarchy works fine. Didn't test changing editor at this time. add that to later verification.

Need to be able to delete files that I don't need/want any more. Add delete file/folder to right click.

noticed that the right click menu doesn't strictly follow what it looks like in other applications. Does omarchy ship with one specific? Noticed that my file browseruses one that also differs a bit from when rightclicking in chromium.

## Check after fixes.

Menu now feels better when right clicking. 

Deleting a file that is open in preview doesn't close the tab. Not sure here what the best action here is. Should an open window simply close when deleting the file it belongs to? 
If it stays, it should ask if I want to save or discard it when i manually close it later on. To make sure I don't lose any data.

the red border when file of same name exist is clear. 

Escape when deciding not to create the file after all simply drops it and works great. 

When marking a file and pressing delete should also delete the file. 

the nautilus right click menu looks different from the one we made. But i realized that a lot of applications use their own custom right click menus. So we simply need to make sure we design it well and that it looks good. 
